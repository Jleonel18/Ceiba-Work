use std::future::poll_fn;
use std::sync::Mutex;
use std::task::Poll;

use crate::application::ports::{AccountRepository, SaveFirstOutcome, SaveOutcome, StorageError};
use crate::domain::{Account, AccountId, IdentityEvent, TeamCode, Username};

/// Hands control to the other tasks once, as a real database call would.
/// Without it two registrations "at the same time" would run one after the
/// other and no scenario could catch a race.
pub(super) async fn yield_now() {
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

#[derive(Debug, Default)]
struct State {
    accounts: Vec<Account>,
    events: Vec<IdentityEvent>,
    team_code: Option<TeamCode>,
}

impl State {
    /// Stores the events, or none of them if any identifier is repeated.
    fn append(&mut self, events: &[IdentityEvent]) -> Result<(), StorageError> {
        let mut stored = self.events.clone();
        for event in events {
            if stored.iter().any(|other| other.id() == event.id()) {
                return Err(StorageError {
                    message: format!("event {} is already stored", event.id()),
                });
            }
            stored.push(event.clone());
        }
        self.events = stored;
        Ok(())
    }
}

/// Keeps accounts and their events in memory instead of a database.
#[derive(Debug, Default)]
pub struct InMemoryAccountRepository {
    // One lock for both, so an account and its events change together.
    state: Mutex<State>,
}

impl InMemoryAccountRepository {
    /// Every event stored so far, in order.
    pub fn stored_events(&self) -> Vec<IdentityEvent> {
        self.state.lock().unwrap().events.clone()
    }
}

impl AccountRepository for InMemoryAccountRepository {
    async fn count(&self) -> Result<u64, StorageError> {
        let count = self.state.lock().unwrap().accounts.len() as u64;
        yield_now().await;
        Ok(count)
    }

    async fn find_by_id(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state.accounts.iter().find(|a| a.id() == id).cloned())
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .accounts
            .iter()
            .find(|a| a.username() == username)
            .cloned())
    }

    async fn save(
        &self,
        account: &Account,
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state.lock().unwrap();
        let taken = state
            .accounts
            .iter()
            .any(|a| a.username() == account.username() && a.id() != account.id());
        if taken {
            return Ok(SaveOutcome::UsernameTaken);
        }
        let email_taken = account.email().is_some_and(|email| {
            state
                .accounts
                .iter()
                .any(|a| a.email() == Some(email) && a.id() != account.id())
        });
        if email_taken {
            return Ok(SaveOutcome::EmailTaken);
        }
        // A copy read before a password change does not overwrite it.
        let stale = state.accounts.iter().any(|stored| {
            let version = stored.credential_version();
            let same_password = version == account.credential_version()
                && stored.password_hash() == account.password_hash();
            let next_password = version.checked_add(1) == Some(account.credential_version());
            stored.id() == account.id() && !same_password && !next_password
        });
        if stale {
            return Ok(SaveOutcome::Stale);
        }
        // Events first: if they cannot be stored, the account is not either.
        state.append(events)?;
        // Same identifier: it is an update of the account already stored.
        state.accounts.retain(|a| a.id() != account.id());
        state.accounts.push(account.clone());
        Ok(SaveOutcome::Saved)
    }

    async fn save_first(
        &self,
        account: &Account,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<SaveFirstOutcome, StorageError> {
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state.lock().unwrap();
        if !state.accounts.is_empty() {
            return Ok(SaveFirstOutcome::NotFirst);
        }
        state.append(events)?;
        state.accounts.push(account.clone());
        state.team_code = Some(team_code.clone());
        Ok(SaveFirstOutcome::Saved)
    }

    async fn list(&self) -> Result<Vec<Account>, StorageError> {
        Ok(self.state.lock().unwrap().accounts.clone())
    }

    async fn team_code(&self) -> Result<Option<TeamCode>, StorageError> {
        Ok(self.state.lock().unwrap().team_code.clone())
    }
}
