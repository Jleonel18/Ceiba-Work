use ceiba_kernel::{Id, Timestamp};

use super::events::IdentityEvent;
use super::organization::{OrganizationId, OrganizationMember, OrganizationRole};
use super::password::PasswordHash;
use super::password_reset::PasswordResetId;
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

/// Reason why a text is not a valid [`Email`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailViolation {
    /// Nothing but spaces.
    Missing,
    TooLong,
    /// Not `name@domain.tld`: no `@` or more than one, a name with
    /// characters an address cannot have or dots out of place, or a domain
    /// that is not dot-separated labels of letters, digits and hyphens.
    Malformed,
}

/// Email address of an account. Every new account needs one (D8); it is not
/// used to log in, which is done with the [`Username`].
///
/// It is stored trimmed and in lowercase, so the same address written with
/// other capitals is the same email.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Email(String);

/// Hides the address, so it does not end up in a log by accident (D64).
impl std::fmt::Debug for Email {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Email(****)")
    }
}

impl Email {
    /// Maximum length in bytes (UTF-8), the limit of an address in SMTP.
    /// An accented letter takes two.
    pub const MAX_LENGTH: usize = 254;

    pub fn new(text: &str) -> Result<Self, EmailViolation> {
        let value = text.trim().to_lowercase();
        if value.is_empty() {
            return Err(EmailViolation::Missing);
        }
        if value.len() > Self::MAX_LENGTH {
            return Err(EmailViolation::TooLong);
        }
        let Some((local, domain)) = value.split_once('@') else {
            return Err(EmailViolation::Malformed);
        };
        if !is_local_part(local) || !is_domain(domain) {
            return Err(EmailViolation::Malformed);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The name before the `@`, in the unquoted form of SMTP (RFC 5321): at most
/// 64 bytes (UTF-8, so fewer characters when they are accented), dot-separated runs of letters, digits and the symbols an
/// address may have, with no dot at either end or two in a row.
fn is_local_part(local: &str) -> bool {
    const SYMBOLS: &str = "!#$%&'*+/=?^_`{|}~-";
    local.len() <= 64
        && local.split('.').all(|run| {
            !run.is_empty()
                && run
                    .chars()
                    .all(|c| c.is_alphanumeric() || SYMBOLS.contains(c))
        })
}

/// The domain after the `@`: at least two dot-separated labels of letters,
/// digits and hyphens, each of 1 to 63 bytes (UTF-8) and without a hyphen at
/// either end.
fn is_domain(domain: &str) -> bool {
    let labels: Vec<&str> = domain.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}

/// Reason why an account is not deactivated (E1-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeactivateViolation {
    AlreadyDeactivated,
    /// The local account (D63) could never come back: it has no password.
    LocalAccount,
    /// It is the Owner of these organizations, which would be left with
    /// nobody to run them: the ownership is transferred first (E18-5).
    IsOwner(Vec<OrganizationId>),
}

/// Identity of a person or service in a server. It is global: the same
/// account belongs to any number of organizations, and has no role of its
/// own; its role lives in each membership (D22).
///
/// Fields are private: the only way to change an account is through methods
/// that keep its invariants.
#[derive(Debug, Clone)]
pub struct Account {
    id: AccountId,
    username: Username,
    /// `None` only for accounts created before the email was required, and
    /// for the local account (D63).
    email: Option<Email>,
    /// `None` only for the local account of local mode (D63), which never
    /// logs in.
    password_hash: Option<PasswordHash>,
    credential_version: u32,
    active: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Account {
    /// The credential version of a new account.
    pub const FIRST_CREDENTIAL_VERSION: u32 = 1;

    /// Creates a new, active account and the event that announces it.
    ///
    /// `event_id` identifies the event, so it can be stored and delivered
    /// exactly once. An account is only registered together with its first
    /// membership: see `Organization::found` and
    /// `Organization::admit_with_code`.
    pub fn register(
        id: AccountId,
        event_id: Id,
        username: Username,
        email: Email,
        password_hash: PasswordHash,
        now: Timestamp,
    ) -> (Self, IdentityEvent) {
        let event = IdentityEvent::AccountRegistered {
            event_id,
            account_id: id,
            username: username.clone(),
            occurred_at: now,
        };
        let account = Self {
            id,
            username,
            email: Some(email),
            password_hash: Some(password_hash),
            credential_version: Self::FIRST_CREDENTIAL_VERSION,
            active: true,
            created_at: now,
            updated_at: now,
        };
        (account, event)
    }

    /// Creates the local account of local mode (E13-1, D63) and the event
    /// that announces it: a username, and neither email nor password, so it
    /// can never log in and never has sessions. It is only created together
    /// with its organization, as its Owner, by `OpenLocalWorkspace`; the
    /// server never creates one.
    ///
    /// Its password cannot change either: changing it needs a session, and
    /// a one-time code is never issued to the owner of an organization.
    pub fn local(
        id: AccountId,
        event_id: Id,
        username: Username,
        now: Timestamp,
    ) -> (Self, IdentityEvent) {
        let event = IdentityEvent::AccountRegistered {
            event_id,
            account_id: id,
            username: username.clone(),
            occurred_at: now,
        };
        let account = Self {
            id,
            username,
            email: None,
            password_hash: None,
            credential_version: Self::FIRST_CREDENTIAL_VERSION,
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
        email: Option<Email>,
        password_hash: Option<PasswordHash>,
        credential_version: u32,
        active: bool,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            username,
            email,
            password_hash,
            credential_version,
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
        self.password_hash = Some(password_hash);
        self.credential_version = self.credential_version.saturating_add(1);
        self.updated_at = now;
        IdentityEvent::PasswordChanged {
            event_id,
            account_id: self.id,
            session_id: kept_session,
            occurred_at: now,
        }
    }

    /// The person sets a new password with a one-time code an owner or an admin
    /// of their organization issued (E1-6), and the event that announces it. Like
    /// [`Self::change_password`], it moves the credential version one
    /// forward, so no session of the account started before keeps working.
    ///
    /// Whoever calls checks first that the code works for this account.
    pub fn reset_password(
        &mut self,
        event_id: Id,
        password_hash: PasswordHash,
        reset_id: PasswordResetId,
        now: Timestamp,
    ) -> IdentityEvent {
        self.password_hash = Some(password_hash);
        self.credential_version = self.credential_version.saturating_add(1);
        self.updated_at = now;
        IdentityEvent::PasswordResetCompleted {
            event_id,
            reset_id,
            account_id: self.id,
            occurred_at: now,
        }
    }

    /// The person deactivates their own account in the whole server (E1-10).
    /// `memberships` are all the memberships of the account: they are saved
    /// with it, each with a new revision (D25).
    ///
    /// The credential version moves one forward, so whatever was open ends
    /// for good, also after coming back: sessions, personal tokens, one-time
    /// codes and offers of ownership. The password stays the same.
    ///
    /// Whoever calls checks first that the person knows the password.
    pub fn deactivate(
        &mut self,
        event_id: Id,
        memberships: &mut [OrganizationMember],
        now: Timestamp,
    ) -> Result<IdentityEvent, DeactivateViolation> {
        if !self.active {
            return Err(DeactivateViolation::AlreadyDeactivated);
        }
        if self.is_local() {
            return Err(DeactivateViolation::LocalAccount);
        }
        let owned: Vec<_> = memberships
            .iter()
            .filter(|member| member.role() == OrganizationRole::Owner)
            .map(OrganizationMember::organization_id)
            .collect();
        if !owned.is_empty() {
            return Err(DeactivateViolation::IsOwner(owned));
        }
        self.active = false;
        Ok(IdentityEvent::AccountDeactivated {
            event_id,
            account_id: self.id,
            organization_ids: self.activation_changed(memberships, now),
            occurred_at: now,
        })
    }

    /// The person comes back (E1-10), with everything they had in each
    /// organization. `None`, with nothing changed, if the account is already
    /// active. As in [`Self::deactivate`], `memberships` are all of them, the
    /// credential version moves forward, and whoever calls checks the
    /// password first.
    pub fn reactivate(
        &mut self,
        event_id: Id,
        memberships: &mut [OrganizationMember],
        now: Timestamp,
    ) -> Option<IdentityEvent> {
        if self.active {
            return None;
        }
        self.active = true;
        Some(IdentityEvent::AccountReactivated {
            event_id,
            account_id: self.id,
            organization_ids: self.activation_changed(memberships, now),
            occurred_at: now,
        })
    }

    fn activation_changed(
        &mut self,
        memberships: &mut [OrganizationMember],
        now: Timestamp,
    ) -> Vec<OrganizationId> {
        self.credential_version = self.credential_version.saturating_add(1);
        self.updated_at = now;
        memberships
            .iter_mut()
            .map(|member| {
                member.account_activation_changed(now);
                member.organization_id()
            })
            .collect()
    }

    pub fn id(&self) -> AccountId {
        self.id
    }

    pub fn username(&self) -> &Username {
        &self.username
    }

    /// `None` only for accounts created before the email was required, and
    /// for the local account (D63).
    pub fn email(&self) -> Option<&Email> {
        self.email.as_ref()
    }

    /// `None` only for the local account (D63): there is no password to
    /// check, so it never logs in.
    pub fn password_hash(&self) -> Option<&PasswordHash> {
        self.password_hash.as_ref()
    }

    /// Whether this is the local account of local mode (D63).
    pub fn is_local(&self) -> bool {
        self.password_hash.is_none()
    }

    /// Grows by one with each new password, and each time the account is
    /// deactivated or reactivated (E1-10). A session records the version
    /// it was started with and only works while it is still this one, so a
    /// login that was checked against an older password never works, however
    /// late its session is stored.
    pub fn credential_version(&self) -> u32 {
        self.credential_version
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

    #[test]
    fn email_debug_hides_the_address() {
        let email = Email::new("ana@example.com").unwrap();
        assert_eq!(format!("{email:?}"), "Email(****)");
    }

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn account() -> Account {
        let now = at("2026-12-30T10:00:00Z");
        Account::register(
            AccountId::new(Id::new_v7(now)),
            Id::new_v7(now),
            Username::new("luis").unwrap(),
            Email::new("luis@ejemplo.com").unwrap(),
            PasswordHash::new("hash"),
            now,
        )
        .0
    }

    fn membership(account: &Account, role: OrganizationRole) -> OrganizationMember {
        let now = at("2026-12-30T10:00:00Z");
        OrganizationMember::restore(
            OrganizationId::new(Id::new_v7(now)),
            account.id(),
            role,
            None,
            4,
            2,
            now,
            now,
        )
    }

    #[test]
    fn deactivating_and_coming_back_moves_every_revision_and_keeps_the_rest() {
        let mut account = account();
        let mut memberships = [
            membership(&account, OrganizationRole::Admin),
            membership(&account, OrganizationRole::Member),
        ];
        let organizations: Vec<_> = memberships.iter().map(|m| m.organization_id()).collect();
        let later = at("2026-12-30T11:00:00Z");

        let event = account
            .deactivate(Id::new_v7(later), &mut memberships, later)
            .unwrap();
        assert!(!account.is_active());
        assert_eq!(account.credential_version(), 2);
        assert_eq!(account.updated_at(), later);
        assert!(matches!(
            event,
            IdentityEvent::AccountDeactivated { organization_ids, .. }
                if organization_ids == organizations
        ));
        assert_eq!(
            account.deactivate(Id::new_v7(later), &mut memberships, later),
            Err(DeactivateViolation::AlreadyDeactivated)
        );

        assert!(
            account
                .reactivate(Id::new_v7(later), &mut memberships, later)
                .is_some()
        );
        assert!(account.is_active());
        assert_eq!(account.credential_version(), 3);
        assert_eq!(account.password_hash(), Some(&PasswordHash::new("hash")));
        assert_eq!(memberships[0].role(), OrganizationRole::Admin);
        for member in &memberships {
            assert_eq!(member.revision(), 6);
            assert_eq!(member.admission_revision(), 2);
        }
        // Already active: nothing changes.
        assert_eq!(
            account.reactivate(Id::new_v7(later), &mut memberships, later),
            None
        );
        assert_eq!(account.credential_version(), 3);
    }

    #[test]
    fn an_owner_and_the_local_account_are_not_deactivated() {
        let now = at("2026-12-30T10:00:00Z");
        let mut account = account();
        let mut memberships = [
            membership(&account, OrganizationRole::Member),
            membership(&account, OrganizationRole::Owner),
        ];
        assert_eq!(
            account.deactivate(Id::new_v7(now), &mut memberships, now),
            Err(DeactivateViolation::IsOwner(vec![
                memberships[1].organization_id()
            ]))
        );
        assert!(account.is_active());
        assert_eq!(memberships[0].revision(), 4);

        let (mut local, _) = Account::local(
            AccountId::new(Id::new_v7(now)),
            Id::new_v7(now),
            Username::new("local").unwrap(),
            now,
        );
        assert_eq!(
            local.deactivate(Id::new_v7(now), &mut [], now),
            Err(DeactivateViolation::LocalAccount)
        );
    }

    #[test]
    fn emails_are_trimmed_and_lowercased() {
        assert_eq!(
            Email::new("  Ana.Lopez@Ejemplo.COM ").unwrap().as_str(),
            "ana.lopez@ejemplo.com"
        );
    }

    #[test]
    fn well_formed_emails_are_accepted() {
        for text in [
            "ana@ejemplo.com",
            "ana.lopez+ceiba@correo.ejemplo.es",
            "ana_99@mi-empresa.co",
            "josé@ejemplo.com",
        ] {
            assert!(Email::new(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn malformed_emails_are_rejected() {
        assert_eq!(Email::new("   "), Err(EmailViolation::Missing));
        for text in [
            "ana",
            "@ejemplo.com",
            "ana@",
            "ana@ejemplo",
            "ana@@ejemplo.com",
            "ana@ejemplo@com.es",
            "ana lopez@ejemplo.com",
            "ana@.ejemplo.com",
            "ana@ejemplo.com.",
            "ana@ejemplo..com",
            "ana@ejem/plo.com",
            "ana@-ejemplo.com",
            "ana@ejemplo-.com",
            "ana..lopez@ejemplo.com",
            ".ana@ejemplo.com",
            "ana.@ejemplo.com",
            "ana(lopez)@ejemplo.com",
        ] {
            assert_eq!(Email::new(text), Err(EmailViolation::Malformed), "{text}");
        }
        let long = format!("{}@ejemplo.com", "a".repeat(250));
        assert_eq!(Email::new(&long), Err(EmailViolation::TooLong));
    }

    #[test]
    fn the_limits_count_bytes_not_characters() {
        // 32 accented letters are 64 bytes: the most a name can have.
        let name = "é".repeat(32);
        assert!(Email::new(&format!("{name}@ejemplo.com")).is_ok());
        // 33 are 33 characters but 66 bytes.
        let name = "é".repeat(33);
        assert_eq!(
            Email::new(&format!("{name}@ejemplo.com")),
            Err(EmailViolation::Malformed)
        );

        let label = "ñ".repeat(31);
        assert!(Email::new(&format!("ana@{label}.com")).is_ok());
        let label = "ñ".repeat(32);
        assert_eq!(
            Email::new(&format!("ana@{label}.com")),
            Err(EmailViolation::Malformed)
        );

        // 127 two-byte letters are 254 bytes before even adding the domain.
        let domain = format!("{}.com", "ñ".repeat(60));
        let long = format!("ana@{domain}.{}.es", "ñ".repeat(62));
        assert!(long.chars().count() <= Email::MAX_LENGTH);
        assert_eq!(Email::new(&long), Err(EmailViolation::TooLong));
    }

    #[test]
    fn the_local_account_has_neither_email_nor_password() {
        let now = at("2026-12-11T15:00:00Z");
        let id = AccountId::new(Id::new_v7(now));
        let event_id = Id::new_v7(now);

        let (account, event) = Account::local(id, event_id, Username::new("ana").unwrap(), now);

        assert!(account.is_local());
        assert!(account.is_active());
        assert_eq!(account.email(), None);
        assert_eq!(account.password_hash(), None);
        assert_eq!(
            account.credential_version(),
            Account::FIRST_CREDENTIAL_VERSION
        );
        assert_eq!(
            event,
            IdentityEvent::AccountRegistered {
                event_id,
                account_id: id,
                username: Username::new("ana").unwrap(),
                occurred_at: now,
            }
        );
    }

    #[test]
    fn a_registered_account_is_not_local() {
        let now = at("2026-12-11T15:00:00Z");
        let (account, _) = Account::register(
            AccountId::new(Id::new_v7(now)),
            Id::new_v7(now),
            Username::new("ana").unwrap(),
            Email::new("ana@ejemplo.com").unwrap(),
            PasswordHash::new("hash"),
            now,
        );
        assert!(!account.is_local());
    }

    #[test]
    fn resetting_the_password_replaces_the_hash_and_moves_the_version() {
        let registered_at = at("2026-11-10T15:00:00Z");
        let (mut account, _) = Account::register(
            AccountId::new(Id::new_v7(registered_at)),
            Id::new_v7(registered_at),
            Username::new("luis").unwrap(),
            Email::new("luis@ejemplo.com").unwrap(),
            PasswordHash::new("old-hash"),
            registered_at,
        );
        let reset_id = PasswordResetId::new(Id::new_v7(registered_at));
        let event_id = Id::new_v7(registered_at);
        let reset_at = at("2026-11-12T09:30:00Z");

        let event =
            account.reset_password(event_id, PasswordHash::new("new-hash"), reset_id, reset_at);

        assert_eq!(
            account.password_hash(),
            Some(&PasswordHash::new("new-hash"))
        );
        assert_eq!(account.credential_version(), 2);
        assert_eq!(account.updated_at(), reset_at);
        assert_eq!(
            event,
            IdentityEvent::PasswordResetCompleted {
                event_id,
                reset_id,
                account_id: account.id(),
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
            Email::new("ana@ejemplo.com").unwrap(),
            PasswordHash::new("old-hash"),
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

        assert_eq!(
            account.password_hash(),
            Some(&PasswordHash::new("new-hash"))
        );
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
