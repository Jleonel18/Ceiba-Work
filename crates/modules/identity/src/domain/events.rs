use ceiba_kernel::Timestamp;

use super::account::{AccountId, ServerRole, Username};

/// Domain events of the identity module. Every state change emits one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityEvent {
    AccountRegistered {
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
}
