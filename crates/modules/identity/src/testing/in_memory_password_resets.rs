use std::sync::Mutex;

use crate::application::ports::{PasswordResetRepository, StorageError};
use crate::domain::{IdentityEvent, PasswordReset, SessionTokenHash};

#[derive(Debug, Default)]
struct State {
    resets: Vec<PasswordReset>,
    events: Vec<IdentityEvent>,
}

/// Keeps the codes to reset a password, and their events, in memory instead
/// of a database.
#[derive(Debug, Default)]
pub struct InMemoryPasswordResetRepository {
    // One lock for both, so a code and its events change together.
    state: Mutex<State>,
}

impl InMemoryPasswordResetRepository {
    /// Every event stored so far, in order.
    pub fn stored_events(&self) -> Vec<IdentityEvent> {
        self.state.lock().unwrap().events.clone()
    }
}

fn error(message: String) -> StorageError {
    StorageError { message }
}

impl PasswordResetRepository for InMemoryPasswordResetRepository {
    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<PasswordReset>, StorageError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .resets
            .iter()
            .find(|r| r.token_hash() == token_hash)
            .cloned())
    }

    async fn save(
        &self,
        reset: &PasswordReset,
        events: &[IdentityEvent],
    ) -> Result<(), StorageError> {
        let mut state = self.state.lock().unwrap();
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
        for (index, event) in events.iter().enumerate() {
            let repeated = state.events.iter().any(|e| e.id() == event.id())
                || events[..index].iter().any(|e| e.id() == event.id());
            if repeated {
                return Err(error(format!("event {} is already stored", event.id())));
            }
        }
        state.events.extend_from_slice(events);
        state.resets.retain(|r| r.id() != reset.id());
        state.resets.push(reset.clone());
        Ok(())
    }
}
