//! Keeps Argon2id off the threads that serve requests (D20, D27).

use ceiba_identity::application::ports::{PasswordHasher, SecurityError};
use ceiba_identity::domain::{Password, PasswordHash};
use tokio::runtime::{Handle, RuntimeFlavor};

/// A password hasher whose every call tells the runtime that this thread is
/// about to block, so the other tasks queued on it move to another worker
/// instead of waiting hundreds of milliseconds behind Argon2id.
///
/// The `PasswordHasher` port is synchronous and the use cases call it from
/// async code, so the work cannot be awaited on a blocking pool
/// (`spawn_blocking`) without changing the port. `block_in_place` needs no
/// such change: it hands this worker's queue to a fresh worker and lets the
/// current thread run the hash to the end, then becomes a worker again.
///
/// **Requires the multi-threaded runtime.** `block_in_place` panics on a
/// current-thread runtime, so the binary builds its runtime explicitly as
/// multi-threaded. Elsewhere (a current-thread runtime, or no runtime at
/// all) the call simply runs inline: correct, only without the hand-over.
///
/// How many threads can be inside at once is bounded by the HTTP adapter's
/// cap on password checks (`max_password_checks`, one per core by default,
/// D28): every route that hashes or verifies takes a place first, so the
/// threads the runtime adds to replace blocked workers stay within that cap
/// and never grow with the number of requests.
#[derive(Debug, Default)]
pub struct YieldingPasswordHasher<H> {
    inner: H,
}

impl<H> YieldingPasswordHasher<H> {
    pub fn new(inner: H) -> Self {
        Self { inner }
    }
}

/// Runs `work`, handing the worker's other tasks over first when the
/// runtime allows it.
fn off_the_worker<T>(work: impl FnOnce() -> T) -> T {
    match Handle::try_current().map(|handle| handle.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(work),
        _ => work(),
    }
}

impl<H: PasswordHasher> PasswordHasher for YieldingPasswordHasher<H> {
    fn hash(&self, password: &Password) -> Result<PasswordHash, SecurityError> {
        off_the_worker(|| self.inner.hash(password))
    }

    fn verify(&self, plaintext: &str, hash: &PasswordHash) -> Result<bool, SecurityError> {
        off_the_worker(|| self.inner.verify(plaintext, hash))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use ceiba_security::Argon2idPasswordHasher;

    use super::*;

    fn password() -> Password {
        Password::new("Clave-de-Prueba-1").unwrap()
    }

    #[test]
    fn hashes_and_verifies_like_the_inner_hasher_without_a_runtime() {
        let hasher = YieldingPasswordHasher::new(Argon2idPasswordHasher::default());
        let hash = hasher.hash(&password()).unwrap();
        assert!(hasher.verify("Clave-de-Prueba-1", &hash).unwrap());
        assert!(!hasher.verify("otra", &hash).unwrap());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn runs_inline_on_a_current_thread_runtime_instead_of_panicking() {
        let hasher = YieldingPasswordHasher::new(Argon2idPasswordHasher::default());
        let hash = hasher.hash(&password()).unwrap();
        assert!(hasher.verify("Clave-de-Prueba-1", &hash).unwrap());
    }

    /// A hasher that blocks its thread until released, as a slow Argon2id
    /// would.
    #[derive(Default)]
    struct Stuck {
        entered: AtomicBool,
        released: AtomicBool,
    }

    impl PasswordHasher for Stuck {
        fn hash(&self, _: &Password) -> Result<PasswordHash, SecurityError> {
            self.entered.store(true, Ordering::SeqCst);
            while !self.released.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(PasswordHash::new("done"))
        }

        fn verify(&self, _: &str, _: &PasswordHash) -> Result<bool, SecurityError> {
            Ok(true)
        }
    }

    /// With a single worker, a hash that blocks it would freeze every other
    /// task; with the hand-over, a task spawned while the hash blocks still
    /// runs.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn other_tasks_keep_running_while_a_hash_blocks() {
        let stuck = Arc::new(YieldingPasswordHasher::new(Stuck::default()));
        let hashing = tokio::spawn({
            let stuck = Arc::clone(&stuck);
            async move { stuck.hash(&password()) }
        });
        // This thread runs the test, not the worker, so it may block.
        while !stuck.inner.entered.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let (ran, other_ran) = std::sync::mpsc::channel();
        tokio::spawn(async move { ran.send(()).unwrap() });
        let outcome = other_ran.recv_timeout(Duration::from_secs(10));
        stuck.inner.released.store(true, Ordering::SeqCst);
        assert!(outcome.is_ok(), "the blocked hash froze the only worker");
        hashing.await.unwrap().unwrap();
    }
}
