//! In-memory adapters of the identity ports, for tests only.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::sync::Mutex;
use std::task::Poll;

use ceiba_identity::application::ports::{
    AccountRepository, EventPublisher, PasswordHasher, SaveFirstOutcome, SaveOutcome, StorageError,
};
use ceiba_identity::domain::{Account, IdentityEvent, Password, PasswordHash, Username};
use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};

/// Hands control to the other tasks once, as a real database call would.
/// Without it two registrations "at the same time" would run one after the
/// other and no scenario could catch a race.
async fn yield_now() {
    let mut yielded = false;
    poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// Keeps the accounts in a vector instead of a database.
#[derive(Debug, Default)]
pub struct InMemoryAccountRepository {
    accounts: Mutex<Vec<Account>>,
}

impl AccountRepository for InMemoryAccountRepository {
    async fn count(&self) -> Result<u64, StorageError> {
        let count = self.accounts.lock().unwrap().len() as u64;
        yield_now().await;
        Ok(count)
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        let accounts = self.accounts.lock().unwrap();
        Ok(accounts.iter().find(|a| a.username() == username).cloned())
    }

    async fn save(&self, account: &Account) -> Result<SaveOutcome, StorageError> {
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut accounts = self.accounts.lock().unwrap();
        let taken = accounts
            .iter()
            .any(|a| a.username() == account.username() && a.id() != account.id());
        if taken {
            return Ok(SaveOutcome::UsernameTaken);
        }
        // Same identifier: it is an update of the account already stored.
        accounts.retain(|a| a.id() != account.id());
        accounts.push(account.clone());
        Ok(SaveOutcome::Saved)
    }

    async fn save_first(&self, account: &Account) -> Result<SaveFirstOutcome, StorageError> {
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut accounts = self.accounts.lock().unwrap();
        if !accounts.is_empty() {
            return Ok(SaveFirstOutcome::NotFirst);
        }
        accounts.push(account.clone());
        Ok(SaveFirstOutcome::Saved)
    }
}

/// Fast, predictable stand-in for Argon2id: prefixes the plaintext.
#[derive(Debug, Default)]
pub struct FakePasswordHasher;

impl PasswordHasher for FakePasswordHasher {
    fn hash(&self, password: &Password) -> PasswordHash {
        PasswordHash::new(format!("hashed:{}", password.expose()))
    }
}

/// Remembers every published event so the steps can assert on them.
#[derive(Debug, Default)]
pub struct RecordingEventPublisher {
    published: Mutex<Vec<IdentityEvent>>,
}

impl RecordingEventPublisher {
    pub fn published(&self) -> Vec<IdentityEvent> {
        self.published.lock().unwrap().clone()
    }
}

impl EventPublisher for RecordingEventPublisher {
    async fn publish(&self, event: IdentityEvent) -> Result<(), StorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
    }
}

/// A clock stopped at the instant the scenario sets.
#[derive(Debug)]
pub struct FixedClock {
    now: Mutex<Timestamp>,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            now: Mutex::new(Timestamp::UNIX_EPOCH),
        }
    }
}

impl FixedClock {
    pub fn set(&self, now: Timestamp) {
        *self.now.lock().unwrap() = now;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        *self.now.lock().unwrap()
    }
}

/// Hands out the identifiers the scenario queued, in order. With none
/// queued it generates a real one, for scenarios that do not care.
#[derive(Debug, Default)]
pub struct QueuedIdGenerator {
    queued: Mutex<VecDeque<Id>>,
}

impl QueuedIdGenerator {
    pub fn queue(&self, id: Id) {
        self.queued.lock().unwrap().push_back(id);
    }
}

impl IdGenerator for QueuedIdGenerator {
    fn generate(&self) -> Id {
        let queued = self.queued.lock().unwrap().pop_front();
        queued.unwrap_or_else(|| Id::new_v7(Timestamp::UNIX_EPOCH))
    }
}
