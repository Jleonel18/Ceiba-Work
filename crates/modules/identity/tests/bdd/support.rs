//! In-memory adapters of the identity ports, for tests only.

use std::sync::Mutex;

use ceiba_identity::application::ports::{
    AccountRepository, EventPublisher, PasswordHasher, StorageError,
};
use ceiba_identity::domain::{Account, IdentityEvent, Password, PasswordHash, Username};

/// Keeps the accounts in a vector instead of a database.
#[derive(Debug, Default)]
pub struct InMemoryAccountRepository {
    accounts: Mutex<Vec<Account>>,
}

impl AccountRepository for InMemoryAccountRepository {
    async fn count(&self) -> Result<u64, StorageError> {
        Ok(self.accounts.lock().unwrap().len() as u64)
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        let accounts = self.accounts.lock().unwrap();
        Ok(accounts.iter().find(|a| a.username() == username).cloned())
    }

    async fn save(&self, account: &Account) -> Result<(), StorageError> {
        let mut accounts = self.accounts.lock().unwrap();
        accounts.retain(|a| a.username() != account.username());
        accounts.push(account.clone());
        Ok(())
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
