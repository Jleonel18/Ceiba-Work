use std::sync::{Arc, Mutex, MutexGuard};

use super::in_memory::{State, yield_now};
use crate::application::ports::{PasswordResetRepository, SaveIssuedResetOutcome, StorageError};
use crate::domain::{IdentityEvent, OrganizationMember, PasswordReset, SessionTokenHash};
use ceiba_kernel::Timestamp;

/// Keeps the codes to reset a password in memory instead of a database, in
/// the same state as the accounts and organizations of
/// [`InMemoryAccountRepository`](super::InMemoryAccountRepository); get it
/// with its `password_resets()`. Sharing the state is what lets issuing a
/// code check the issuer's membership in the same step, as one database
/// transaction would.
#[derive(Debug, Clone)]
pub struct InMemoryPasswordResetRepository {
    state: Arc<Mutex<State>>,
}

impl InMemoryPasswordResetRepository {
    pub(super) fn new(state: Arc<Mutex<State>>) -> Self {
        Self { state }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// Every code stored so far, used or not.
    pub fn stored_resets(&self) -> Vec<PasswordReset> {
        self.state().resets.clone()
    }

    /// Every event stored so far in this storage, in order.
    pub fn stored_events(&self) -> Vec<IdentityEvent> {
        self.state().events.clone()
    }
}

fn error(message: String) -> StorageError {
    StorageError { message }
}

/// Stores `reset` and its events, or nothing: the rules of
/// [`PasswordResetRepository::save`], with the lock already held.
fn store(
    state: &mut State,
    reset: &PasswordReset,
    events: &[IdentityEvent],
) -> Result<(), StorageError> {
    let already_used = state
        .resets
        .iter()
        .any(|r| r.id() == reset.id() && r.used_at().is_some());
    if already_used {
        return Ok(());
    }
    let shares_token = state
        .resets
        .iter()
        .any(|r| r.token_hash() == reset.token_hash() && r.id() != reset.id());
    if shares_token {
        return Err(error("another code has the same token hash".to_owned()));
    }
    // Events first: if they cannot be stored, the code is not either.
    state.append(events)?;
    state.resets.retain(|r| r.id() != reset.id());
    state.resets.push(reset.clone());
    Ok(())
}

impl PasswordResetRepository for InMemoryPasswordResetRepository {
    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<PasswordReset>, StorageError> {
        Ok(self
            .state()
            .resets
            .iter()
            .find(|r| r.token_hash() == token_hash)
            .cloned())
    }

    async fn save_issued(
        &self,
        reset: &PasswordReset,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<SaveIssuedResetOutcome, StorageError> {
        if actor.account_id() != reset.issued_by() {
            return Err(error("the actor is not who issued the code".to_owned()));
        }
        yield_now().await;
        // Check and save under the same lock, with no await in between.
        let mut state = self.state();
        if !state.actor_unchanged(actor) {
            return Ok(SaveIssuedResetOutcome::Stale);
        }
        // A code is issued once: its identifier belongs to no stored code.
        if state.resets.iter().any(|r| r.id() == reset.id()) {
            return Err(error(
                "a code with that identifier is already stored".to_owned(),
            ));
        }
        store(&mut state, reset, events)?;
        Ok(SaveIssuedResetOutcome::Saved)
    }

    async fn save(
        &self,
        reset: &PasswordReset,
        events: &[IdentityEvent],
    ) -> Result<(), StorageError> {
        store(&mut self.state(), reset, events)
    }

    async fn forget_ended(&self, now: Timestamp) -> Result<(), StorageError> {
        self.state()
            .resets
            .retain(|reset| !reset.is_forgettable(now));
        Ok(())
    }
}
