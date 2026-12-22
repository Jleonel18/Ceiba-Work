use std::time::Duration;

use ceiba_kernel::{Id, Timestamp};

use super::account::AccountId;
use super::events::IdentityEvent;
use super::organization::OrganizationId;
use super::session::SessionTokenHash;

/// Identifier of a [`PasswordReset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PasswordResetId(Id);

impl PasswordResetId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// A one-time code an owner or an admin of an organization issues so a
/// member who forgot their password chooses a new one themselves (E1-6).
/// Whoever issues it never learns the new password.
///
/// The code is a secret of the same kind as a session token: it is handed
/// out once and only its hash is stored. It works once, for a limited time,
/// and only while the account keeps the credential version it was issued
/// for: any change of password, by this code or otherwise, leaves it
/// useless.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordReset {
    id: PasswordResetId,
    account_id: AccountId,
    token_hash: SessionTokenHash,
    issued_by: AccountId,
    credential_version: u32,
    issued_at: Timestamp,
    expires_at: Timestamp,
    used_at: Option<Timestamp>,
    updated_at: Timestamp,
}

impl PasswordReset {
    /// How long a code works after it is issued.
    pub const VALIDITY: Duration = Duration::from_secs(24 * 60 * 60);

    /// How long a code is kept after it was used or expired. It does nothing
    /// any more; its events stay in the history.
    pub const KEPT_AFTER_END: Duration = Duration::from_secs(90 * 24 * 60 * 60);

    /// Issues a code for `account_id`, whose credential version is now
    /// `credential_version`, and the event that announces it. `issued_by`
    /// does it as an owner or an admin of `organization_id`.
    #[allow(clippy::too_many_arguments)]
    pub fn issue(
        id: PasswordResetId,
        event_id: Id,
        account_id: AccountId,
        token_hash: SessionTokenHash,
        issued_by: AccountId,
        organization_id: OrganizationId,
        credential_version: u32,
        now: Timestamp,
    ) -> (Self, IdentityEvent) {
        let expires_at = now.saturating_add(Self::VALIDITY);
        let event = IdentityEvent::PasswordResetIssued {
            event_id,
            reset_id: id,
            organization_id,
            account_id,
            issued_by,
            expires_at,
            occurred_at: now,
        };
        let reset = Self {
            id,
            account_id,
            token_hash,
            issued_by,
            credential_version,
            issued_at: now,
            expires_at,
            used_at: None,
            updated_at: now,
        };
        (reset, event)
    }

    /// Rebuilds a code from stored data. It emits no event.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: PasswordResetId,
        account_id: AccountId,
        token_hash: SessionTokenHash,
        issued_by: AccountId,
        credential_version: u32,
        issued_at: Timestamp,
        expires_at: Timestamp,
        used_at: Option<Timestamp>,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            account_id,
            token_hash,
            issued_by,
            credential_version,
            issued_at,
            expires_at,
            used_at,
            updated_at,
        }
    }

    /// Whether the code still sets a password for an account at
    /// `credential_version`: not used, not expired, and issued for that
    /// version.
    pub fn works(&self, credential_version: u32, now: Timestamp) -> bool {
        self.used_at.is_none()
            && now < self.expires_at
            && self.credential_version == credential_version
    }

    /// Whether the code ended [`Self::KEPT_AFTER_END`] ago or more: it can be
    /// deleted.
    pub fn is_forgettable(&self, now: Timestamp) -> bool {
        self.used_at
            .unwrap_or(self.expires_at)
            .saturating_add(Self::KEPT_AFTER_END)
            <= now
    }

    /// Spends the code. It emits no event of its own: the account emits
    /// `PasswordResetCompleted`, which names this code.
    pub fn mark_used(&mut self, now: Timestamp) {
        if self.used_at.is_none() {
            self.used_at = Some(now);
            self.updated_at = now;
        }
    }

    pub fn id(&self) -> PasswordResetId {
        self.id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    pub fn token_hash(&self) -> &SessionTokenHash {
        &self.token_hash
    }

    pub fn issued_by(&self) -> AccountId {
        self.issued_by
    }

    pub fn credential_version(&self) -> u32 {
        self.credential_version
    }

    pub fn issued_at(&self) -> Timestamp {
        self.issued_at
    }

    pub fn expires_at(&self) -> Timestamp {
        self.expires_at
    }

    pub fn used_at(&self) -> Option<Timestamp> {
        self.used_at
    }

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

    fn issue() -> PasswordReset {
        let now = at("2026-11-10T15:00:00Z");
        PasswordReset::issue(
            PasswordResetId::new(Id::new_v7(now)),
            Id::new_v7(now),
            AccountId::new(Id::new_v7(now)),
            SessionTokenHash::new("hash"),
            AccountId::new(Id::new_v7(now)),
            OrganizationId::new(Id::new_v7(now)),
            1,
            now,
        )
        .0
    }

    #[test]
    fn works_for_a_day_and_only_for_its_credential_version() {
        let reset = issue();
        assert_eq!(reset.expires_at(), at("2026-11-11T15:00:00Z"));
        assert!(reset.works(1, at("2026-11-11T14:59:59.999Z")));
        assert!(!reset.works(1, at("2026-11-11T15:00:00Z")));
        assert!(!reset.works(2, at("2026-11-10T16:00:00Z")));
    }

    #[test]
    fn works_once() {
        let mut reset = issue();
        let used_at = at("2026-11-10T16:00:00Z");
        reset.mark_used(used_at);
        assert!(!reset.works(1, at("2026-11-10T16:00:01Z")));
        reset.mark_used(at("2026-11-10T17:00:00Z"));
        assert_eq!(reset.used_at(), Some(used_at));
    }
}
