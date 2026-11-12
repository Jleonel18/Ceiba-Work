use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AccountRepository, EventPublisher, SaveSessionOutcome, SessionRepository, SessionTokens,
    StorageError,
};
use crate::domain::{AccountId, SessionId, SessionPolicy};

/// Who is behind a valid session token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Authenticated {
    pub account_id: AccountId,
    pub session_id: SessionId,
}

/// Why a session token was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthenticateError {
    /// Unknown, expired or revoked: the client must log in again.
    InvalidSession,
    Storage(StorageError),
}

impl From<StorageError> for AuthenticateError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: finds out which account a session token belongs to, on every
/// request that brings one (E1-3).
pub struct Authenticate<'a, A, S, T, E, C, G> {
    accounts: &'a A,
    sessions: &'a S,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    policy: SessionPolicy,
}

impl<'a, A, S, T, E, C, G> Authenticate<'a, A, S, T, E, C, G>
where
    A: AccountRepository,
    S: SessionRepository,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        accounts: &'a A,
        sessions: &'a S,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        policy: SessionPolicy,
    ) -> Self {
        Self {
            accounts,
            sessions,
            tokens,
            events,
            clock,
            ids,
            policy,
        }
    }

    pub async fn execute(&self, token: &str) -> Result<Authenticated, AuthenticateError> {
        let now = self.clock.now();
        let session = self
            .sessions
            .find_by_token_hash(&self.tokens.hash(token))
            .await?
            .filter(|session| session.is_active(now));
        let Some(mut session) = session else {
            return Err(AuthenticateError::InvalidSession);
        };

        // A deactivated account loses its sessions too (E1-7), and so does a
        // session started with a password that has changed since (E1-4).
        let account = self.accounts.find_by_id(session.account_id()).await?;
        if !account.is_some_and(|account| {
            account.is_active() && account.credential_version() == session.credential_version()
        }) {
            return Err(AuthenticateError::InvalidSession);
        }

        if let Some(event) = session.renew(self.ids.generate(), self.policy, now) {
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

        Ok(Authenticated {
            account_id: session.account_id(),
            session_id: session.id(),
        })
    }
}
