use std::sync::Mutex;

use crate::application::ports::{SessionRepository, StorageError};
use crate::domain::{AccountId, IdentityEvent, Session, SessionId, SessionTokenHash};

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
        let state = self.state.lock().unwrap();
        Ok(state
            .sessions
            .iter()
            .filter(|s| s.account_id() == account_id)
            .cloned()
            .collect())
    }

    async fn save(&self, session: &Session, events: &[IdentityEvent]) -> Result<(), StorageError> {
        let mut state = self.state.lock().unwrap();
        let already_revoked = state
            .sessions
            .iter()
            .any(|s| s.id() == session.id() && s.revoked_at().is_some());
        if already_revoked {
            return Ok(());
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
        state.events.extend_from_slice(events);
        state.sessions.retain(|s| s.id() != session.id());
        state.sessions.push(session.clone());
        Ok(())
    }
}
