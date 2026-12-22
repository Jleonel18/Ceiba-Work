use std::time::Duration;

use ceiba_kernel::{Id, Timestamp};

use super::account::{Account, AccountId};
use super::events::IdentityEvent;
use super::organization::OrganizationId;
use super::session::{SessionToken, SessionTokenHash};

/// Identifier of an [`AccessToken`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccessTokenId(Id);

impl AccessTokenId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// What a person calls one of their tokens, to know later what it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessTokenName(String);

/// The name is empty, too long, or has characters nobody sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidAccessTokenName;

impl AccessTokenName {
    pub const MAX_LENGTH: usize = 60;

    pub fn new(text: &str) -> Result<Self, InvalidAccessTokenName> {
        let trimmed = text.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > Self::MAX_LENGTH
            || trimmed.chars().any(char::is_control)
        {
            return Err(InvalidAccessTokenName);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What whoever holds the token may do, always within what its person may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessLevel {
    Read,
    Write,
}

impl AccessLevel {
    /// The name it is stored and sent with.
    pub fn id(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Read, Self::Write]
            .into_iter()
            .find(|known| known.id() == id)
    }
}

/// Where a token stands. In the order a list shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccessTokenStatus {
    Active,
    /// The password of its person changed after it was created.
    PasswordChanged,
    /// Its person revoked it.
    Revoked,
    /// Its time ran out.
    Expired,
}

/// A personal token (E1-12): lets an application or an assistant act as its
/// person in one organization, without their password. Once created, the only
/// thing that changes in it is that it is revoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessToken {
    id: AccessTokenId,
    account_id: AccountId,
    organization_id: OrganizationId,
    name: AccessTokenName,
    access: AccessLevel,
    token_hash: SessionTokenHash,
    credential_version: u32,
    created_at: Timestamp,
    expires_at: Timestamp,
    revoked_at: Option<Timestamp>,
}

impl AccessToken {
    /// How every token begins, so that whoever finds one knows what it is.
    pub const PREFIX: &'static str = "ceiba_";

    pub const DURATION: Duration = Duration::from_secs(365 * 24 * 60 * 60);

    /// How long it is kept after it ended, as with a session.
    pub const KEPT_AFTER_END: Duration = Duration::from_secs(90 * 24 * 60 * 60);

    /// The text handed out, once, for a secret just generated.
    pub fn text(secret: &SessionToken) -> SessionToken {
        SessionToken::new(format!("{}{}", Self::PREFIX, secret.expose()))
    }

    /// A new token of `account`, and the event that announces it. It works
    /// while the account keeps the password it has now.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        id: AccessTokenId,
        event_id: Id,
        account: &Account,
        organization_id: OrganizationId,
        name: AccessTokenName,
        access: AccessLevel,
        token_hash: SessionTokenHash,
        now: Timestamp,
    ) -> (Self, IdentityEvent) {
        let token = Self {
            id,
            account_id: account.id(),
            organization_id,
            name,
            access,
            token_hash,
            credential_version: account.credential_version(),
            created_at: now,
            expires_at: now.saturating_add(Self::DURATION),
            revoked_at: None,
        };
        let event = IdentityEvent::AccessTokenCreated {
            event_id,
            token_id: id,
            account_id: token.account_id,
            organization_id,
            access,
            expires_at: token.expires_at,
            occurred_at: now,
        };
        (token, event)
    }

    /// Rebuilds a token from stored data. It emits no event.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: AccessTokenId,
        account_id: AccountId,
        organization_id: OrganizationId,
        name: AccessTokenName,
        access: AccessLevel,
        token_hash: SessionTokenHash,
        credential_version: u32,
        created_at: Timestamp,
        expires_at: Timestamp,
        revoked_at: Option<Timestamp>,
    ) -> Self {
        Self {
            id,
            account_id,
            organization_id,
            name,
            access,
            token_hash,
            credential_version,
            created_at,
            expires_at,
            revoked_at,
        }
    }

    /// Where it stands, given the credential version its account has now.
    pub fn status(&self, credential_version: u32, now: Timestamp) -> AccessTokenStatus {
        if self.revoked_at.is_some() {
            AccessTokenStatus::Revoked
        } else if now >= self.expires_at {
            AccessTokenStatus::Expired
        } else if self.credential_version != credential_version {
            AccessTokenStatus::PasswordChanged
        } else {
            AccessTokenStatus::Active
        }
    }

    /// Whether it ended [`Self::KEPT_AFTER_END`] ago or more: it can be
    /// deleted.
    pub fn is_forgettable(&self, now: Timestamp) -> bool {
        self.revoked_at
            .unwrap_or(self.expires_at)
            .saturating_add(Self::KEPT_AFTER_END)
            <= now
    }

    /// Revokes it. One that was already revoked or expired stays as it is,
    /// with no event.
    pub fn revoke(&mut self, event_id: Id, now: Timestamp) -> Option<IdentityEvent> {
        if self.revoked_at.is_some() || now >= self.expires_at {
            return None;
        }
        self.revoked_at = Some(now);
        Some(IdentityEvent::AccessTokenRevoked {
            event_id,
            token_id: self.id,
            account_id: self.account_id,
            occurred_at: now,
        })
    }

    pub fn id(&self) -> AccessTokenId {
        self.id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn name(&self) -> &AccessTokenName {
        &self.name
    }

    pub fn access(&self) -> AccessLevel {
        self.access
    }

    pub fn token_hash(&self) -> &SessionTokenHash {
        &self.token_hash
    }

    pub fn credential_version(&self) -> u32 {
        self.credential_version
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn expires_at(&self) -> Timestamp {
        self.expires_at
    }

    pub fn revoked_at(&self) -> Option<Timestamp> {
        self.revoked_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_only_text_that_is_seen() {
        assert_eq!(
            AccessTokenName::new("  Claude  ").map(|name| name.as_str().to_owned()),
            Ok("Claude".to_owned())
        );
        for wrong in ["", "   ", "dos\nlíneas", "nulo\0"] {
            assert_eq!(AccessTokenName::new(wrong), Err(InvalidAccessTokenName));
        }
        assert!(AccessTokenName::new(&"ñ".repeat(60)).is_ok());
        assert!(AccessTokenName::new(&"ñ".repeat(61)).is_err());
    }

    #[test]
    fn every_access_is_found_by_its_id() {
        for access in [AccessLevel::Read, AccessLevel::Write] {
            assert_eq!(AccessLevel::from_id(access.id()), Some(access));
        }
        assert_eq!(AccessLevel::from_id("admin"), None);
    }

    #[test]
    fn a_token_begins_with_its_prefix() {
        let text = AccessToken::text(&SessionToken::new("abc"));
        assert_eq!(text.expose(), "ceiba_abc");
    }
}
