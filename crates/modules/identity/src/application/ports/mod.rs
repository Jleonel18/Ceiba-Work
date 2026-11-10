//! Output ports of the identity module: traits the use cases depend on.
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production.
//!
//! I/O ports are asynchronous. They are declared as `fn -> impl Future + Send`
//! (implementors can simply write `async fn`) so the futures can run on a
//! multi-threaded server without an extra dependency.

use std::future::Future;

use crate::domain::{Account, IdentityEvent, Password, PasswordHash, Username};

/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// Persistence of accounts.
pub trait AccountRepository {
    /// Number of accounts in the server, active or not.
    fn count(&self) -> impl Future<Output = Result<u64, StorageError>> + Send;

    fn find_by_username(
        &self,
        username: &Username,
    ) -> impl Future<Output = Result<Option<Account>, StorageError>> + Send;

    fn save(&self, account: &Account) -> impl Future<Output = Result<(), StorageError>> + Send;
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
