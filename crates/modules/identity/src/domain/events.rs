use ceiba_kernel::{Id, Timestamp};

use super::account::{AccountId, ServerRole, Username};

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
}

impl IdentityEvent {
    /// Stable name of the event, as listed in `docs/dominio.md`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::AccountRegistered { .. } => "AccountRegistered",
        }
    }

    /// Identifier of this event, unique among all the events ever stored.
    pub fn id(&self) -> Id {
        match self {
            Self::AccountRegistered { event_id, .. } => *event_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::AccountRegistered { occurred_at, .. } => *occurred_at,
        }
    }
}
