use ceiba_kernel::{Id, Timestamp};

use super::events::IdentityEvent;
use super::password::PasswordHash;
use super::session::SessionId;

/// Identifier of an [`Account`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccountId(Id);

impl AccountId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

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
    id: AccountId,
    username: Username,
    password_hash: PasswordHash,
    credential_version: u32,
    server_role: ServerRole,
    active: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Account {
    /// The credential version of an account that never changed its password.
    pub const FIRST_CREDENTIAL_VERSION: u32 = 1;

    /// Creates a new, active account and the event that announces it.
    ///
    /// `event_id` identifies the event, so it can be stored and delivered
    /// exactly once.
    pub fn register(
        id: AccountId,
        event_id: Id,
        username: Username,
        password_hash: PasswordHash,
        server_role: ServerRole,
        now: Timestamp,
    ) -> (Self, IdentityEvent) {
        let event = IdentityEvent::AccountRegistered {
            event_id,
            account_id: id,
            username: username.clone(),
            server_role,
            occurred_at: now,
        };
        let account = Self {
            id,
            username,
            password_hash,
            credential_version: Self::FIRST_CREDENTIAL_VERSION,
            server_role,
            active: true,
            created_at: now,
            updated_at: now,
        };
        (account, event)
    }

    /// Rebuilds an account from stored data. It emits no event: nothing
    /// happened, the account is only being read back.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: AccountId,
        username: Username,
        password_hash: PasswordHash,
        credential_version: u32,
        server_role: ServerRole,
        active: bool,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            username,
            password_hash,
            credential_version,
            server_role,
            active,
            created_at,
            updated_at,
        }
    }

    /// Replaces the password and returns the event that announces it.
    /// `kept_session` is the session the change is made from.
    ///
    /// The credential version moves one forward, which leaves out every
    /// session started with the previous password: see
    /// [`Self::credential_version`].
    ///
    /// The account only knows hashes, so whoever calls checks first that the
    /// person knows the current password and that the new one is different.
    pub fn change_password(
        &mut self,
        event_id: Id,
        password_hash: PasswordHash,
        kept_session: SessionId,
        now: Timestamp,
    ) -> IdentityEvent {
        self.password_hash = password_hash;
        self.credential_version = self.credential_version.saturating_add(1);
        self.updated_at = now;
        IdentityEvent::PasswordChanged {
            event_id,
            account_id: self.id,
            session_id: kept_session,
            occurred_at: now,
        }
    }

    /// A server admin sets a new password for this account, and the event
    /// that announces it. Like [`Self::change_password`], it moves the
    /// credential version one forward, so no session of the account started
    /// before keeps working.
    ///
    /// Whoever calls checks first that `reset_by` is an active server admin.
    pub fn reset_password(
        &mut self,
        event_id: Id,
        password_hash: PasswordHash,
        reset_by: AccountId,
        now: Timestamp,
    ) -> IdentityEvent {
        self.password_hash = password_hash;
        self.credential_version = self.credential_version.saturating_add(1);
        self.updated_at = now;
        IdentityEvent::PasswordReset {
            event_id,
            account_id: self.id,
            reset_by,
            occurred_at: now,
        }
    }

    pub fn id(&self) -> AccountId {
        self.id
    }

    pub fn username(&self) -> &Username {
        &self.username
    }

    pub fn password_hash(&self) -> &PasswordHash {
        &self.password_hash
    }

    /// How many passwords the account has had. A session records the version
    /// it was started with and only works while it is still this one, so a
    /// login that was checked against an older password never works, however
    /// late its session is stored.
    pub fn credential_version(&self) -> u32 {
        self.credential_version
    }

    pub fn server_role(&self) -> ServerRole {
        self.server_role
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    /// When the account last changed. Every method that changes it must
    /// move this forward.
    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    #[test]
    fn resetting_the_password_replaces_the_hash_and_moves_the_version() {
        let registered_at = at("2026-11-10T15:00:00Z");
        let (mut account, _) = Account::register(
            AccountId::new(Id::new_v7(registered_at)),
            Id::new_v7(registered_at),
            Username::new("luis").unwrap(),
            PasswordHash::new("old-hash"),
            ServerRole::User,
            registered_at,
        );
        let admin = AccountId::new(Id::new_v7(registered_at));
        let event_id = Id::new_v7(registered_at);
        let reset_at = at("2026-11-12T09:30:00Z");

        let event =
            account.reset_password(event_id, PasswordHash::new("new-hash"), admin, reset_at);

        assert_eq!(account.password_hash(), &PasswordHash::new("new-hash"));
        assert_eq!(account.credential_version(), 2);
        assert_eq!(account.updated_at(), reset_at);
        assert_eq!(
            event,
            IdentityEvent::PasswordReset {
                event_id,
                account_id: account.id(),
                reset_by: admin,
                occurred_at: reset_at,
            }
        );
    }

    #[test]
    fn changing_the_password_replaces_the_hash_and_moves_updated_at() {
        let registered_at = at("2026-11-10T15:00:00Z");
        let (mut account, _) = Account::register(
            AccountId::new(Id::new_v7(registered_at)),
            Id::new_v7(registered_at),
            Username::new("ana").unwrap(),
            PasswordHash::new("old-hash"),
            ServerRole::User,
            registered_at,
        );
        assert_eq!(account.credential_version(), 1);
        let event_id = Id::new_v7(registered_at);
        let session_id = SessionId::new(Id::new_v7(registered_at));
        let changed_at = at("2026-11-12T09:30:00Z");

        let event = account.change_password(
            event_id,
            PasswordHash::new("new-hash"),
            session_id,
            changed_at,
        );

        assert_eq!(account.password_hash(), &PasswordHash::new("new-hash"));
        assert_eq!(account.credential_version(), 2);
        assert_eq!(account.updated_at(), changed_at);
        assert_eq!(account.created_at(), registered_at);
        assert_eq!(
            event,
            IdentityEvent::PasswordChanged {
                event_id,
                account_id: account.id(),
                session_id,
                occurred_at: changed_at,
            }
        );
    }
}
