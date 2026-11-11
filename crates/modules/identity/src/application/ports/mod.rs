//! Output ports of the identity module: traits the use cases depend on.
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production.
//!
//! I/O ports are asynchronous. They are declared as `fn -> impl Future + Send`
//! (implementors can simply write `async fn`) so the futures can run on a
//! multi-threaded server without an extra dependency.
//!
//! The clock and the identifier generator are ports too, but they are shared
//! by every module, so their traits live in the kernel.

use std::future::Future;

use crate::domain::{Account, IdentityEvent, Password, PasswordHash, Username};

/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What happened when trying to save the first account of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFirstOutcome {
    Saved,
    /// The server already had an account, so nothing was saved.
    NotFirst,
}

/// What happened when trying to save an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    /// Another account already has that username, so nothing was saved.
    UsernameTaken,
}

/// Persistence of accounts.
pub trait AccountRepository {
    /// Number of accounts in the server, active or not.
    ///
    /// The answer can be stale by the time it is used: never decide on it
    /// alone whether an account is the first one, use [`Self::save_first`].
    fn count(&self) -> impl Future<Output = Result<u64, StorageError>> + Send;

    fn find_by_username(
        &self,
        username: &Username,
    ) -> impl Future<Output = Result<Option<Account>, StorageError>> + Send;

    /// Saves a new account, or the changes of one that already exists.
    ///
    /// A username belongs to one account only. The check and the save are
    /// one atomic operation: when several accounts with the same username
    /// are saved at the same time, exactly one gets [`SaveOutcome::Saved`].
    fn save(
        &self,
        account: &Account,
    ) -> impl Future<Output = Result<SaveOutcome, StorageError>> + Send;

    /// Saves the account only if the server has no account yet.
    ///
    /// The check and the save are one atomic operation: when several run at
    /// the same time, exactly one gets [`SaveFirstOutcome::Saved`].
    fn save_first(
        &self,
        account: &Account,
    ) -> impl Future<Output = Result<SaveFirstOutcome, StorageError>> + Send;
}

/// One-way password hashing (Argon2id in production).
pub trait PasswordHasher {
    fn hash(&self, password: &Password) -> PasswordHash;
}

/// Delivers domain events to whoever listens (history, notifications...).
pub trait EventPublisher {
    fn publish(
        &self,
        event: IdentityEvent,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;
}
