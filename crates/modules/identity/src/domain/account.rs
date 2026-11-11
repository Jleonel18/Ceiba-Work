use super::events::IdentityEvent;
use super::password::PasswordHash;

/// Role of an account at server (instance) level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerRole {
    Admin,
    User,
}

/// Reason why a text is not a valid [`Username`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsernameViolation {
    TooShort,
    TooLong,
    InvalidCharacter,
    /// The first character is not a letter.
    InvalidStart,
    /// The last character is not a letter or a digit.
    InvalidEnd,
    /// Two dots, underscores or hyphens in a row.
    ConsecutiveSeparators,
}

/// Login identifier of an account: unique in the server and immutable.
///
/// It ends up in `@username` mentions and URLs, hence the narrow alphabet.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Username(String);

impl Username {
    /// Minimum number of characters.
    pub const MIN_LENGTH: usize = 3;
    /// Maximum number of characters.
    pub const MAX_LENGTH: usize = 32;

    /// Validates the rules: between [`Self::MIN_LENGTH`] and
    /// [`Self::MAX_LENGTH`] characters, only ASCII lowercase letters, digits,
    /// dot, underscore and hyphen; it starts with a letter, ends with a
    /// letter or a digit and never has two separators in a row. The text is never normalized.
    pub fn new(value: &str) -> Result<Self, UsernameViolation> {
        let length = value.chars().count();
        if length < Self::MIN_LENGTH {
            return Err(UsernameViolation::TooShort);
        }
        if length > Self::MAX_LENGTH {
            return Err(UsernameViolation::TooLong);
        }
        if !value.chars().all(is_allowed) {
            return Err(UsernameViolation::InvalidCharacter);
        }
        if !value.starts_with(|c: char| c.is_ascii_lowercase()) {
            return Err(UsernameViolation::InvalidStart);
        }
        if !value.ends_with(|c: char| c.is_ascii_alphanumeric()) {
            return Err(UsernameViolation::InvalidEnd);
        }
        if value
            .as_bytes()
            .windows(2)
            .any(|pair| pair.iter().all(|byte| is_separator(char::from(*byte))))
        {
            return Err(UsernameViolation::ConsecutiveSeparators);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_allowed(character: char) -> bool {
    character.is_ascii_lowercase() || character.is_ascii_digit() || is_separator(character)
}

fn is_separator(character: char) -> bool {
    matches!(character, '.' | '_' | '-')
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
