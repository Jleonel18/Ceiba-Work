use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{EventPublisher, SaveSessionOutcome, SessionRepository, StorageError};
use crate::domain::{AccountId, SessionId};

/// Why a session was not closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogOutError {
    /// The session belongs to another account, or does not exist: the answer
    /// is the same, so nobody learns which sessions exist.
    NotYourSession,
    Storage(StorageError),
}

impl From<StorageError> for LogOutError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a person closes one of their sessions, the one they are using
/// or another one from their list (E1-3).
pub struct LogOut<'a, S, E, C, G> {
    sessions: &'a S,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, S, E, C, G> LogOut<'a, S, E, C, G>
where
    S: SessionRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(sessions: &'a S, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            sessions,
            events,
            clock,
            ids,
        }
    }

    /// `actor` is the account that asks. Closing a session that no longer
    /// works succeeds and changes nothing.
    pub async fn execute(&self, actor: AccountId, session: SessionId) -> Result<(), LogOutError> {
        let session = self.sessions.find_by_id(session).await?;
        let Some(mut session) = session.filter(|session| session.account_id() == actor) else {
            return Err(LogOutError::NotYourSession);
        };
        if let Some(event) = session.revoke(self.ids.generate(), self.clock.now()) {
            let outcome = self
                .sessions
                .save(&session, std::slice::from_ref(&event))
                .await?;
            // Another request may have closed it first: then nothing was
            // stored, and there is nothing to announce.
            if outcome == SaveSessionOutcome::Saved {
                // Best effort: the event is already stored.
                let _ = self.events.publish(event).await;
            }
        }
        Ok(())
    }
}
