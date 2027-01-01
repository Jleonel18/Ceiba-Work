use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::authorization::member_allowed_to;
use super::ports::{
    AccountRepository, EventPublisher, KnownDeviceRepository, LoginAttemptRepository,
    OrganizationRepository, PasswordHasher, PasswordResetRepository, SaveIssuedResetOutcome,
    SaveOutcome, SaveSessionOutcome, SecurityError, SessionRepository, SessionTokens, StorageError,
};
use crate::domain::{
    Account, AccountId, IdentityEvent, OrganizationAction, OrganizationId, OrganizationMember,
    Password, PasswordPolicyViolation, PasswordReset, PasswordResetId, SessionToken, Username,
};

/// A code that was just issued. The code is handed out only here: whoever
/// issued it passes it on to the person, who uses it with [`CompletePasswordReset`].
pub struct IssuedPasswordReset {
    pub code: SessionToken,
    pub expires_at: Timestamp,
}

/// Why no code was issued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssuePasswordResetError {
    /// Only an active Owner or Admin of the organization issues codes.
    NotAllowed,
    /// No member of the organization has that username. An account of
    /// another organization gets this same answer, so nobody learns it
    /// exists.
    AccountNotFound,
    /// Nobody issues a code for themselves: they change their password with
    /// `ChangePassword`, which asks for the current one.
    OwnAccount,
    /// The account is the Owner of an organization (this one or another):
    /// nobody may take its password away.
    TargetIsOwner,
    /// The account also belongs to another organization; its password holds
    /// there too, so this organization alone may not reset it.
    BelongsToAnotherOrganization,
    /// The account is deactivated: a code would not work for it.
    AccountDeactivated,
    /// The actor's authority changed while this was being done: it was
    /// expelled or changed role, or its account was deactivated. No code
    /// was stored; ask again, and the authorization is checked anew.
    Changed,
    Storage(StorageError),
    Security(SecurityError),
}

impl From<StorageError> for IssuePasswordResetError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for IssuePasswordResetError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: the Owner or an Admin of an organization issues a one-time code
/// for a member who forgot their password, so they choose a new one
/// themselves (E1-6). Whoever issues it never learns the new password.
///
/// The account is global and its password holds in every organization it
/// belongs to, so a code is only issued for a member that belongs to no
/// other organization and is the Owner of none (D22).
///
/// Issuing a code changes nothing else: the current password and sessions
/// keep working until the code is used.
pub struct IssuePasswordReset<'a, A, O, R, T, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    resets: &'a R,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, R, T, E, C, G> IssuePasswordReset<'a, A, O, R, T, E, C, G>
where
    A: AccountRepository,
    O: OrganizationRepository,
    R: PasswordResetRepository,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        resets: &'a R,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            organizations,
            resets,
            tokens,
            events,
            clock,
            ids,
        }
    }

    /// `actor` is the Owner or Admin that asks, acting in `organization`;
    /// `username`, the member the code is for.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        username: &str,
    ) -> Result<IssuedPasswordReset, IssuePasswordResetError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::IssuePasswordReset,
        )
        .await?;
        let Some(acting) = allowed else {
            return Err(IssuePasswordResetError::NotAllowed);
        };

        // A text that breaks the username rules cannot be anybody's.
        let account = match Username::new(username) {
            Ok(username) => self.accounts.find_by_username(&username).await?,
            Err(_) => None,
        };
        let Some(account) = account else {
            return Err(IssuePasswordResetError::AccountNotFound);
        };
        if account.id() == actor {
            return Err(IssuePasswordResetError::OwnAccount);
        }
        // An organization that expelled the person, or that they left, no
        // longer counts: it neither lets this one issue the code nor stops it
        // (E1-7, E18-9).
        let mut memberships = self.organizations.memberships_of(account.id()).await?;
        memberships.retain(|member| member.is_present());
        if !memberships
            .iter()
            .any(|member| member.organization_id() == organization)
        {
            return Err(IssuePasswordResetError::AccountNotFound);
        }
        if !memberships
            .iter()
            .all(|member| member.role().accepts_password_reset_by_others())
        {
            return Err(IssuePasswordResetError::TargetIsOwner);
        }
        if memberships.len() > 1 {
            return Err(IssuePasswordResetError::BelongsToAnotherOrganization);
        }
        if !account.is_active() {
            return Err(IssuePasswordResetError::AccountDeactivated);
        }

        let code = self.tokens.generate()?;
        let (reset, event) = PasswordReset::issue(
            PasswordResetId::new(self.ids.generate()),
            self.ids.generate(),
            account.id(),
            self.tokens.hash(code.expose()),
            actor,
            organization,
            account.credential_version(),
            self.clock.now(),
        );
        // Stored only if the actor's authority did not change since it was
        // authorized: checked in the same atomic operation.
        let outcome = self
            .resets
            .save_issued(&reset, &acting, std::slice::from_ref(&event))
            .await?;
        if outcome == SaveIssuedResetOutcome::Stale {
            return Err(IssuePasswordResetError::Changed);
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(event).await;
        Ok(IssuedPasswordReset {
            code,
            expires_at: reset.expires_at(),
        })
    }
}

/// Input of [`CompletePasswordReset`]: raw data as typed by the person.
pub struct CompletePasswordResetCommand {
    pub code: String,
    pub new_password: String,
}

/// Why the password was not set. None of these stores the new password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletePasswordResetError {
    /// Unknown, expired or used, the password changed since it was issued,
    /// the account is deactivated, it is now the Owner of an organization
    /// (whose password nobody else may reset, D22), it now works in another
    /// organization (D105), or whoever issued it may no longer issue codes
    /// (D101): the same answer for all, so nobody
    /// learns which codes exist. The person asks for a new one.
    InvalidCode,
    Password(PasswordPolicyViolation),
    Storage(StorageError),
    Security(SecurityError),
}

impl From<PasswordPolicyViolation> for CompletePasswordResetError {
    fn from(violation: PasswordPolicyViolation) -> Self {
        Self::Password(violation)
    }
}

impl From<StorageError> for CompletePasswordResetError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for CompletePasswordResetError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a person who forgot their password chooses a new one with the
/// code an Owner or an Admin of their organization issued (E1-6). Every
/// session of the account is closed, as when changing the password; the
/// person then logs in with the new one.
///
/// The code is checked again against who the person is now: one issued
/// before they became the Owner of an organization (for example, by an
/// Admin before the server was converted to organizations) no longer works.
/// It is also checked against whoever issued it: it works only while they
/// may still issue codes in an organization of the person (D101). And only
/// while the person works in no other organization: the password would open
/// that one too (D105).
///
/// Every known device of the account is forgotten too (E1-11): the person
/// did not prove who they are from any of them.
pub struct CompletePasswordReset<'a, A, O, R, S, L, K, H, T, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    resets: &'a R,
    sessions: &'a S,
    attempts: &'a L,
    devices: &'a K,
    hasher: &'a H,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, R, S, L, K, H, T, E, C, G> CompletePasswordReset<'a, A, O, R, S, L, K, H, T, E, C, G>
where
    A: AccountRepository,
    O: OrganizationRepository,
    R: PasswordResetRepository,
    S: SessionRepository,
    L: LoginAttemptRepository,
    K: KnownDeviceRepository,
    H: PasswordHasher,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator + Sync,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        resets: &'a R,
        sessions: &'a S,
        attempts: &'a L,
        devices: &'a K,
        hasher: &'a H,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            organizations,
            resets,
            sessions,
            attempts,
            devices,
            hasher,
            tokens,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        command: CompletePasswordResetCommand,
    ) -> Result<(), CompletePasswordResetError> {
        let now = self.clock.now();
        let (mut reset, mut account, memberships) = self.working_code(&command.code, now).await?;
        let new_hash = self.hasher.hash(&Password::new(&command.new_password)?)?;

        // As when changing a password (D21): the sessions first, then the
        // account. Sessions started meanwhile carry the old credential
        // version and never work once the account is saved.
        for mut session in self.sessions.list_by_account(account.id()).await? {
            // A session of a later credential version was opened with a
            // password set after this code was read, by another use of a
            // code at the same time: it is not this reset's to close.
            if session.credential_version() > account.credential_version() {
                continue;
            }
            if let Some(event) = session.revoke(self.ids.generate(), now) {
                let outcome = self
                    .sessions
                    .save(&session, std::slice::from_ref(&event))
                    .await?;
                // Another request may have closed it first: then nothing was
                // stored, and there is nothing to announce.
                if outcome == SaveSessionOutcome::Saved {
                    // Best effort: the event is already stored.
                    self.announce(event).await;
                }
            }
        }

        let event = account.reset_password(self.ids.generate(), new_hash, reset.id(), now);
        let outcome = self
            .accounts
            .save_password_reset(&account, &memberships, std::slice::from_ref(&event))
            .await?;
        match outcome {
            SaveOutcome::Saved => {}
            // The password changed since the code was read, or the person
            // accepted the ownership of an organization (E18-5) or joined
            // another one (E18-2): the code no longer works, and this use of
            // it did not happen.
            SaveOutcome::Stale => return Err(CompletePasswordResetError::InvalidCode),
            // The email does not change here, so its own save cannot find
            // it taken.
            SaveOutcome::EmailTaken => {
                return Err(CompletePasswordResetError::Storage(StorageError {
                    message: "the account could not be saved".to_owned(),
                }));
            }
        }
        self.announce(event).await;

        // The person proved who they are with the code, so the wait for too
        // many attempts goes (E1-11). Best effort, like what follows: the
        // password is already changed, and a wait left behind ends by itself.
        let _ = self.attempts.clear(account.username()).await;
        // Best effort for the same reason: a device left behind only keeps a
        // count of attempts apart, never lets anybody in.
        let forgotten = self
            .devices
            .forget_all_of(account.id(), None, now, self.ids)
            .await;
        for event in forgotten.unwrap_or_default() {
            self.announce(event).await;
        }

        // The password is changed: from here on nothing is an error, so the
        // person is never told it failed when it did not. The credential
        // version moved, so the code no longer works even if marking it used
        // fails; this only records when it was used.
        reset.mark_used(now);
        let _ = self.resets.save(&reset, &[]).await;
        Ok(())
    }

    /// The code and its account, if the code still works.
    async fn working_code(
        &self,
        code: &str,
        now: Timestamp,
    ) -> Result<(PasswordReset, Account, Vec<OrganizationMember>), CompletePasswordResetError> {
        let reset = self
            .resets
            .find_by_token_hash(&self.tokens.hash(code))
            .await?;
        let Some(reset) = reset else {
            return Err(CompletePasswordResetError::InvalidCode);
        };
        let account = self.accounts.find_by_id(reset.account_id()).await?;
        let Some(account) = account else {
            return Err(CompletePasswordResetError::InvalidCode);
        };
        if !account.is_active() || !reset.works(account.credential_version(), now) {
            return Err(CompletePasswordResetError::InvalidCode);
        }
        let memberships = self.organizations.memberships_of(account.id()).await?;
        let accepts = memberships
            .iter()
            .all(|member| member.role().accepts_password_reset_by_others());
        if !accepts || !self.issuer_still_may(&reset, &memberships).await? {
            return Err(CompletePasswordResetError::InvalidCode);
        }
        Ok((reset, account, memberships))
    }

    /// Whether whoever issued the code may still issue one in an
    /// organization of the person, and the person works in no other one.
    /// Expelled memberships count only while the person works nowhere:
    /// expelling them does not end a code already issued, but joining
    /// another organization afterwards does (E18-2), and so does leaving on
    /// one's own (E18-9): nobody there has a say on them any more.
    async fn issuer_still_may(
        &self,
        reset: &PasswordReset,
        memberships: &[OrganizationMember],
    ) -> Result<bool, StorageError> {
        let mut working = memberships.iter().filter(|member| member.is_present());
        let checked: Vec<_> = match (working.next(), working.next()) {
            (Some(_), Some(_)) => return Ok(false),
            (Some(only), None) => vec![only],
            (None, _) => memberships.iter().filter(|m| m.is_expelled()).collect(),
        };
        for member in checked {
            let issuer = member_allowed_to(
                self.accounts,
                self.organizations,
                reset.issued_by(),
                member.organization_id(),
                OrganizationAction::IssuePasswordReset,
            )
            .await?;
            if issuer.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Best effort: the event is already stored.
    async fn announce(&self, event: IdentityEvent) {
        let _ = self.events.publish(event).await;
    }
}
