use std::future::poll_fn;
use std::sync::Mutex;
use std::task::Poll;

use crate::application::ports::{AccountRepository, SaveFirstOutcome, SaveOutcome, StorageError};
use crate::domain::{Account, Username};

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
