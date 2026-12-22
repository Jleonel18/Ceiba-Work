use std::time::Duration;

use ceiba_kernel::{Id, Timestamp};

use super::account::AccountId;
use super::events::IdentityEvent;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Identifier of a [`Session`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(Id);

impl SessionId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// The secret a client keeps to prove which session it holds. It is handed
/// out once, when the session starts, and never stored: only its hash is.
///
/// It has no `Debug` and no `Display`, so it cannot end up in a log.
pub struct SessionToken(String);

impl SessionToken {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The token, to hand it to the client or to hash it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// One-way hash of a [`SessionToken`]: what the storage keeps and searches.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionTokenHash(String);

/// Hides the hash, so it does not end up in a log by accident (D64).
impl std::fmt::Debug for SessionTokenHash {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SessionTokenHash(****)")
    }
}

impl SessionTokenHash {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Name the client gives to the device a session was started from, such as
/// "portátil" or "Chrome en Mac", so the person can tell their sessions apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceName(String);

impl DeviceName {
    /// Longer names are cut: they come from the client, often from a browser
    /// that describes itself at length.
    pub const MAX_LENGTH: usize = 100;

    /// `None` when there is nothing but spaces. The NUL character, which
    /// not every storage engine can keep, is dropped: a name nobody typed
    /// never refuses a login.
    pub fn new(text: &str) -> Option<Self> {
        let storable = text.replace('\0', "");
        let trimmed = storable.trim();
        if trimmed.is_empty() {
            return None;
        }
        Some(Self(trimmed.chars().take(Self::MAX_LENGTH).collect()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether using a session pushes its end further away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionRenewal {
    /// It ends a fixed time after it started, however much it is used.
    Fixed,
    /// Every use moves the end to a full duration after that use, at most
    /// once a day.
    OnUse,
}

/// How long sessions last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionPolicy {
    pub duration: Duration,
    pub renewal: SessionRenewal,
}

impl SessionPolicy {
    pub const DEFAULT_DURATION: Duration = Duration::from_secs(30 * 24 * 60 * 60);

    /// 30 days from the start, however much the session is used (E1-3).
    pub const fn fixed() -> Self {
        Self {
            duration: Self::DEFAULT_DURATION,
            renewal: SessionRenewal::Fixed,
        }
    }

    /// 30 days from the last use.
    pub const fn renewed_on_use() -> Self {
        Self {
            duration: Self::DEFAULT_DURATION,
            renewal: SessionRenewal::OnUse,
        }
    }
}

impl Default for SessionPolicy {
    fn default() -> Self {
        Self::fixed()
    }
}

/// Where a session stands at a given instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SessionStatus {
    Active,
    /// Closed by the person.
    Revoked,
    /// Its time ran out.
    Expired,
}

/// A login of an account from one device. It lets the client act as that
/// account, until it expires or is revoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    id: SessionId,
    account_id: AccountId,
    token_hash: SessionTokenHash,
    device: Option<DeviceName>,
    /// The credential version of the account when the password was checked.
    credential_version: u32,
    started_at: Timestamp,
    expires_at: Timestamp,
    revoked_at: Option<Timestamp>,
    updated_at: Timestamp,
}

impl Session {
    /// How long a session is kept after it was closed or expired, so the
    /// person still sees it in their account for a while. Its events stay in
    /// the history.
    pub const KEPT_AFTER_END: Duration = Duration::from_secs(90 * 24 * 60 * 60);

    /// Starts a session and the event that announces it.
    ///
    /// `credential_version` is the one of the account as it was read to check
    /// the password, not as it may be by now.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        id: SessionId,
        event_id: Id,
        account_id: AccountId,
        token_hash: SessionTokenHash,
        device: Option<DeviceName>,
        credential_version: u32,
        policy: SessionPolicy,
        now: Timestamp,
    ) -> (Self, IdentityEvent) {
        let expires_at = now.saturating_add(policy.duration);
        let event = IdentityEvent::SessionStarted {
            event_id,
            session_id: id,
            account_id,
            expires_at,
            occurred_at: now,
        };
        let session = Self {
            id,
            account_id,
            token_hash,
            device,
            credential_version,
            started_at: now,
            expires_at,
            revoked_at: None,
            updated_at: now,
        };
        (session, event)
    }

    /// Rebuilds a session from stored data. It emits no event.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: SessionId,
        account_id: AccountId,
        token_hash: SessionTokenHash,
        device: Option<DeviceName>,
        credential_version: u32,
        started_at: Timestamp,
        expires_at: Timestamp,
        revoked_at: Option<Timestamp>,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            account_id,
            token_hash,
            device,
            credential_version,
            started_at,
            expires_at,
            revoked_at,
            updated_at,
        }
    }

    pub fn status(&self, now: Timestamp) -> SessionStatus {
        if self.revoked_at.is_some() {
            SessionStatus::Revoked
        } else if now >= self.expires_at {
            SessionStatus::Expired
        } else {
            SessionStatus::Active
        }
    }

    pub fn is_active(&self, now: Timestamp) -> bool {
        self.status(now) == SessionStatus::Active
    }

    /// Whether the session ended [`Self::KEPT_AFTER_END`] ago or more: it can
    /// be deleted.
    pub fn is_forgettable(&self, now: Timestamp) -> bool {
        self.revoked_at
            .unwrap_or(self.expires_at)
            .saturating_add(Self::KEPT_AFTER_END)
            <= now
    }

    /// Closes the session. Closing one that no longer works changes nothing
    /// and emits no event.
    pub fn revoke(&mut self, event_id: Id, now: Timestamp) -> Option<IdentityEvent> {
        if !self.is_active(now) {
            return None;
        }
        self.revoked_at = Some(now);
        self.updated_at = now;
        Some(IdentityEvent::SessionRevoked {
            event_id,
            session_id: self.id,
            account_id: self.account_id,
            occurred_at: now,
        })
    }

    /// Keeps the session working after the password was changed from it, by
    /// moving it to the new credential version of the account. It emits no
    /// event of its own: `PasswordChanged` names the session that is kept.
    /// A session that no longer works stays as it is.
    pub fn keep_after_password_change(&mut self, credential_version: u32, now: Timestamp) {
        if self.is_active(now) {
            self.credential_version = credential_version;
            self.updated_at = now;
        }
    }

    /// Records a use of the session. With [`SessionRenewal::OnUse`] it moves
    /// the end to a full duration after now, but only once a full day has been
    /// gained, so a busy session is not rewritten on every request.
    pub fn renew(
        &mut self,
        event_id: Id,
        policy: SessionPolicy,
        now: Timestamp,
    ) -> Option<IdentityEvent> {
        if policy.renewal == SessionRenewal::Fixed || !self.is_active(now) {
            return None;
        }
        let expires_at = now.saturating_add(policy.duration);
        if expires_at < self.expires_at.saturating_add(DAY) {
            return None;
        }
        self.expires_at = expires_at;
        self.updated_at = now;
        Some(IdentityEvent::SessionRenewed {
            event_id,
            session_id: self.id,
            account_id: self.account_id,
            expires_at,
            occurred_at: now,
        })
    }

    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    pub fn token_hash(&self) -> &SessionTokenHash {
        &self.token_hash
    }

    pub fn device(&self) -> Option<&DeviceName> {
        self.device.as_ref()
    }

    /// The credential version of the account this session was started with.
    /// The session only works while the account is still at this version.
    pub fn credential_version(&self) -> u32 {
        self.credential_version
    }

    pub fn started_at(&self) -> Timestamp {
        self.started_at
    }

    pub fn expires_at(&self) -> Timestamp {
        self.expires_at
    }

    pub fn revoked_at(&self) -> Option<Timestamp> {
        self.revoked_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_name_of_a_device_loses_the_nul_character() {
        let name = DeviceName::new("Firefox\0 · Linux");
        assert_eq!(
            name.as_ref().map(DeviceName::as_str),
            Some("Firefox · Linux")
        );
        assert!(DeviceName::new("\0 \0").is_none());
    }

    #[test]
    fn token_hash_debug_hides_the_hash() {
        let hash = SessionTokenHash::new("a1b2c3");
        assert_eq!(format!("{hash:?}"), "SessionTokenHash(****)");
    }

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn start(policy: SessionPolicy) -> Session {
        Session::start(
            SessionId::new(Id::new_v7(at("2026-11-10T15:00:00Z"))),
            Id::new_v7(at("2026-11-10T15:00:00Z")),
            AccountId::new(Id::new_v7(at("2026-11-10T15:00:00Z"))),
            SessionTokenHash::new("hash"),
            DeviceName::new("portátil"),
            1,
            policy,
            at("2026-11-10T15:00:00Z"),
        )
        .0
    }

    fn event_id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    #[test]
    fn lasts_thirty_days_and_then_expires() {
        let session = start(SessionPolicy::fixed());
        assert_eq!(session.expires_at(), at("2026-12-10T15:00:00Z"));
        assert_eq!(
            session.status(at("2026-12-10T14:59:59.999Z")),
            SessionStatus::Active
        );
        assert_eq!(
            session.status(at("2026-12-10T15:00:00Z")),
            SessionStatus::Expired
        );
    }

    #[test]
    fn revoking_twice_emits_one_event() {
        let mut session = start(SessionPolicy::fixed());
        let now = at("2026-11-11T15:00:00Z");
        assert!(session.revoke(event_id(), now).is_some());
        assert_eq!(session.status(now), SessionStatus::Revoked);
        assert_eq!(session.revoked_at(), Some(now));
        assert!(session.revoke(event_id(), now).is_none());
    }

    #[test]
    fn an_expired_session_is_not_revoked() {
        let mut session = start(SessionPolicy::fixed());
        let later = at("2026-12-11T15:00:00Z");
        assert!(session.revoke(event_id(), later).is_none());
        assert_eq!(session.status(later), SessionStatus::Expired);
    }

    #[test]
    fn a_fixed_session_is_never_renewed() {
        let mut session = start(SessionPolicy::fixed());
        let renewed = session.renew(
            event_id(),
            SessionPolicy::fixed(),
            at("2026-12-01T15:00:00Z"),
        );
        assert!(renewed.is_none());
        assert_eq!(session.expires_at(), at("2026-12-10T15:00:00Z"));
    }

    #[test]
    fn a_session_renewed_on_use_moves_its_end_once_a_day() {
        let policy = SessionPolicy::renewed_on_use();
        let mut session = start(policy);

        // Less than a day gained: nothing to write.
        assert!(
            session
                .renew(event_id(), policy, at("2026-11-11T14:00:00Z"))
                .is_none()
        );

        let event = session.renew(event_id(), policy, at("2026-11-20T15:00:00Z"));
        assert!(matches!(event, Some(IdentityEvent::SessionRenewed { .. })));
        assert_eq!(session.expires_at(), at("2026-12-20T15:00:00Z"));
        assert_eq!(session.updated_at(), at("2026-11-20T15:00:00Z"));
    }

    #[test]
    fn a_session_that_no_longer_works_is_not_renewed() {
        let policy = SessionPolicy::renewed_on_use();
        let mut expired = start(policy);
        assert!(
            expired
                .renew(event_id(), policy, at("2026-12-11T15:00:00Z"))
                .is_none()
        );

        let mut revoked = start(policy);
        revoked.revoke(event_id(), at("2026-11-11T15:00:00Z"));
        assert!(
            revoked
                .renew(event_id(), policy, at("2026-11-20T15:00:00Z"))
                .is_none()
        );
    }

    #[test]
    fn a_session_kept_after_a_password_change_moves_to_the_new_version() {
        let mut session = start(SessionPolicy::fixed());
        let now = at("2026-11-11T15:00:00Z");
        session.keep_after_password_change(2, now);
        assert_eq!(session.credential_version(), 2);
        assert_eq!(session.updated_at(), now);

        let mut revoked = start(SessionPolicy::fixed());
        revoked.revoke(event_id(), now);
        revoked.keep_after_password_change(2, at("2026-11-12T15:00:00Z"));
        assert_eq!(revoked.credential_version(), 1);
        assert_eq!(revoked.updated_at(), now);
    }

    #[test]
    fn device_names_are_trimmed_and_cut() {
        assert_eq!(
            DeviceName::new("  portátil  ").unwrap().as_str(),
            "portátil"
        );
        assert_eq!(DeviceName::new("   "), None);
        let long = "ñ".repeat(150);
        assert_eq!(
            DeviceName::new(&long).unwrap().as_str().chars().count(),
            DeviceName::MAX_LENGTH
        );
    }
}
