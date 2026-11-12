use ceiba_kernel::{Id, Timestamp};

use super::account::{AccountId, ServerRole, Username};
use super::session::SessionId;

/// Domain events of the identity module. Every state change emits one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityEvent {
    AccountRegistered {
        event_id: Id,
        account_id: AccountId,
        username: Username,
        server_role: ServerRole,
        occurred_at: Timestamp,
    },
    /// Carries neither the password nor its hash: an event is kept forever
    /// and read by many.
    PasswordChanged {
        event_id: Id,
        account_id: AccountId,
        /// The session the password was changed from, the only one of the
        /// account that keeps working.
        session_id: SessionId,
        occurred_at: Timestamp,
    },
    /// A server admin set a new password for another account. Carries
    /// neither the password nor its hash.
    PasswordReset {
        event_id: Id,
        account_id: AccountId,
        /// The admin who reset it.
        reset_by: AccountId,
        occurred_at: Timestamp,
    },
    SessionStarted {
        event_id: Id,
        session_id: SessionId,
        account_id: AccountId,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    SessionRenewed {
        event_id: Id,
        session_id: SessionId,
        account_id: AccountId,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    SessionRevoked {
        event_id: Id,
        session_id: SessionId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl IdentityEvent {
    /// Stable name of the event, as listed in `docs/dominio.md`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::AccountRegistered { .. } => "AccountRegistered",
            Self::PasswordChanged { .. } => "PasswordChanged",
            Self::PasswordReset { .. } => "PasswordReset",
            Self::SessionStarted { .. } => "SessionStarted",
            Self::SessionRenewed { .. } => "SessionRenewed",
            Self::SessionRevoked { .. } => "SessionRevoked",
        }
    }

    /// Identifier of this event, unique among all the events ever stored.
    pub fn id(&self) -> Id {
        match self {
            Self::AccountRegistered { event_id, .. }
            | Self::PasswordChanged { event_id, .. }
            | Self::PasswordReset { event_id, .. }
            | Self::SessionStarted { event_id, .. }
            | Self::SessionRenewed { event_id, .. }
            | Self::SessionRevoked { event_id, .. } => *event_id,
        }
    }

    /// The account the event is about.
    pub fn account_id(&self) -> AccountId {
        match self {
            Self::AccountRegistered { account_id, .. }
            | Self::PasswordChanged { account_id, .. }
            | Self::PasswordReset { account_id, .. }
            | Self::SessionStarted { account_id, .. }
            | Self::SessionRenewed { account_id, .. }
            | Self::SessionRevoked { account_id, .. } => *account_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::AccountRegistered { occurred_at, .. }
            | Self::PasswordChanged { occurred_at, .. }
            | Self::PasswordReset { occurred_at, .. }
            | Self::SessionStarted { occurred_at, .. }
            | Self::SessionRenewed { occurred_at, .. }
            | Self::SessionRevoked { occurred_at, .. } => *occurred_at,
        }
    }
}
