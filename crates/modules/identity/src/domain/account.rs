use super::events::IdentityEvent;
use super::password::PasswordHash;

/// Role of an account at server (instance) level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerRole {
    Admin,
    User,
}

/// Login identifier of an account: unique in the server and immutable.
///
/// Its format rules are still undecided, so it accepts any text for now.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Username(String);

impl Username {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Identity of a person or service in a server.
///
/// Fields are private: the only way to change an account is through methods
/// that keep its invariants.
#[derive(Debug, Clone)]
pub struct Account {
    username: Username,
    password_hash: PasswordHash,
    server_role: ServerRole,
    active: bool,
}

impl Account {
    /// Creates a new, active account and the event that announces it.
    pub fn register(
        username: Username,
        password_hash: PasswordHash,
        server_role: ServerRole,
    ) -> (Self, IdentityEvent) {
        let event = IdentityEvent::AccountRegistered {
            username: username.clone(),
            server_role,
        };
        let account = Self {
            username,
            password_hash,
            server_role,
            active: true,
        };
        (account, event)
    }

    pub fn username(&self) -> &Username {
        &self.username
    }

    pub fn password_hash(&self) -> &PasswordHash {
        &self.password_hash
    }

    pub fn server_role(&self) -> ServerRole {
        self.server_role
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}
