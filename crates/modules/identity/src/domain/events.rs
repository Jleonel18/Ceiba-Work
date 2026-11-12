use ceiba_kernel::{Id, Timestamp};

use super::account::{AccountId, ServerRole, Username};
use super::password_reset::PasswordResetId;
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
    /// A server admin issued a one-time code for a person to choose a new
    /// password (E1-6). Carries neither the code nor its hash.
    PasswordResetIssued {
        event_id: Id,
        reset_id: PasswordResetId,
        account_id: AccountId,
        issued_by: AccountId,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    /// The person used the code and chose a new password. Carries neither
    /// the password nor its hash.
    PasswordResetCompleted {
        event_id: Id,
        reset_id: PasswordResetId,
        account_id: AccountId,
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
            Self::PasswordResetIssued { .. } => "PasswordResetIssued",
            Self::PasswordResetCompleted { .. } => "PasswordResetCompleted",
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
            | Self::PasswordResetIssued { event_id, .. }
            | Self::PasswordResetCompleted { event_id, .. }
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
            | Self::PasswordResetIssued { account_id, .. }
            | Self::PasswordResetCompleted { account_id, .. }
            | Self::SessionStarted { account_id, .. }
            | Self::SessionRenewed { account_id, .. }
            | Self::SessionRevoked { account_id, .. } => *account_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::AccountRegistered { occurred_at, .. }
            | Self::PasswordChanged { occurred_at, .. }
            | Self::PasswordResetIssued { occurred_at, .. }
            | Self::PasswordResetCompleted { occurred_at, .. }
            | Self::SessionStarted { occurred_at, .. }
            | Self::SessionRenewed { occurred_at, .. }
            | Self::SessionRevoked { occurred_at, .. } => *occurred_at,
        }
    }
}
