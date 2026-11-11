use std::cmp::Reverse;

use ceiba_kernel::{Clock, Timestamp};

use super::ports::{SessionRepository, StorageError};
use crate::domain::{AccountId, SessionId, SessionStatus};

/// What a person sees of one of their sessions. Never the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: SessionId,
    pub device: Option<String>,
    pub status: SessionStatus,
    pub started_at: Timestamp,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
}

/// Use case: a person lists their sessions, active, revoked and expired,
/// as many websites show the devices logged in (E1-3).
pub struct ListSessions<'a, S, C> {
    sessions: &'a S,
    clock: &'a C,
}

impl<'a, S, C> ListSessions<'a, S, C>
where
    S: SessionRepository,
    C: Clock,
{
    pub fn new(sessions: &'a S, clock: &'a C) -> Self {
        Self { sessions, clock }
    }

    /// `actor` is the account that asks: it only ever sees its own sessions.
    /// Active ones come first, then revoked, then expired; the newest first
    /// within each group.
    pub async fn execute(&self, actor: AccountId) -> Result<Vec<SessionSummary>, StorageError> {
        let now = self.clock.now();
        let mut summaries: Vec<_> = self
            .sessions
            .list_by_account(actor)
            .await?
            .into_iter()
            .map(|session| SessionSummary {
                id: session.id(),
                device: session.device().map(|device| device.as_str().to_owned()),
                status: session.status(now),
                started_at: session.started_at(),
                expires_at: session.expires_at(),
                revoked_at: session.revoked_at(),
            })
            .collect();
        summaries.sort_by_key(|summary| (summary.status, Reverse(summary.started_at)));
        Ok(summaries)
    }
}
