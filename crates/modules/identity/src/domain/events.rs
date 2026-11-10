use super::account::{ServerRole, Username};

/// Domain events of the identity module. Every state change emits one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityEvent {
    AccountRegistered {
        username: Username,
        server_role: ServerRole,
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
