use std::sync::Mutex;

use super::in_memory::yield_now;
use crate::application::ports::{SaveSessionOutcome, SessionRepository, StorageError};
use crate::domain::{AccountId, IdentityEvent, Session, SessionId, SessionTokenHash};
use ceiba_kernel::Timestamp;

#[derive(Debug, Default)]
struct State {
    sessions: Vec<Session>,
    events: Vec<IdentityEvent>,
}

/// Keeps sessions and their events in memory instead of a database.
#[derive(Debug, Default)]
pub struct InMemorySessionRepository {
    // One lock for both, so a session and its events change together.
    state: Mutex<State>,
}

impl InMemorySessionRepository {
    /// Every event stored so far, in order.
    pub fn stored_events(&self) -> Vec<IdentityEvent> {
        self.state.lock().unwrap().events.clone()
    }
}

fn error(message: String) -> StorageError {
    StorageError { message }
}

impl SessionRepository for InMemorySessionRepository {
    async fn find_by_id(&self, id: SessionId) -> Result<Option<Session>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state.sessions.iter().find(|s| s.id() == id).cloned())
    }

    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<Session>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .sessions
            .iter()
            .find(|s| s.token_hash() == token_hash)
            .cloned())
    }

    async fn list_by_account(&self, account_id: AccountId) -> Result<Vec<Session>, StorageError> {
        // As a real database call would, so scenarios can catch races.
        yield_now().await;
        let state = self.state.lock().unwrap();
        Ok(state
            .sessions
            .iter()
            .filter(|s| s.account_id() == account_id)
            .cloned()
            .collect())
    }

    async fn save(
        &self,
        session: &Session,
        events: &[IdentityEvent],
    ) -> Result<SaveSessionOutcome, StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        let already_revoked = state
            .sessions
            .iter()
            .any(|s| s.id() == session.id() && s.revoked_at().is_some());
        if already_revoked {
            return Ok(SaveSessionOutcome::AlreadyRevoked);
        }
        let shares_token = state
            .sessions
            .iter()
            .any(|s| s.token_hash() == session.token_hash() && s.id() != session.id());
        if shares_token {
            return Err(error("another session has the same token hash".to_owned()));
        }
        // Check every event before storing anything.
        for (index, event) in events.iter().enumerate() {
            let repeated = state.events.iter().any(|e| e.id() == event.id())
                || events[..index].iter().any(|e| e.id() == event.id());
            if repeated {
                return Err(error(format!("event {} is already stored", event.id())));
            }
        }
        // The credential version never goes back: a copy read before a
        // password change does not undo it.
        let stored_version = state
            .sessions
            .iter()
            .find(|s| s.id() == session.id())
            .map_or(0, Session::credential_version);
        let saved = Session::restore(
            session.id(),
            session.account_id(),
            session.token_hash().clone(),
            session.device().cloned(),
            session.credential_version().max(stored_version),
            session.started_at(),
            session.expires_at(),
            session.revoked_at(),
            session.updated_at(),
        );
        state.events.extend_from_slice(events);
        state.sessions.retain(|s| s.id() != session.id());
        state.sessions.push(saved);
        Ok(SaveSessionOutcome::Saved)
    }

    async fn forget_ended(&self, now: Timestamp) -> Result<(), StorageError> {
        let mut state = self.state.lock().unwrap();
        state
            .sessions
            .retain(|session| !session.is_forgettable(now));
        Ok(())
    }
}
