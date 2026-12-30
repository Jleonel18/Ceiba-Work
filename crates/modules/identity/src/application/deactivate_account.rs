use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::password_attempts::{CountedAttempt, count_attempt, start_count_again};
use super::ports::{
    AccessTokenRepository, AccountRepository, EventPublisher, KnownDeviceRepository,
    LoginAttemptRepository, OrganizationRepository, PasswordHasher, SaveOutcome,
    SaveSessionOutcome, SecurityError, SessionRepository, SessionTokens, StorageError,
};
use crate::domain::{
    Account, AccountId, DeactivateViolation, IdentityEvent, LoginThrottlePolicy, OrganizationId,
    OrganizationMember, OrganizationRole, SessionId,
};

/// Input of [`DeactivateAccount`]: raw data as typed by the person.
pub struct DeactivateAccountCommand {
    pub password: String,
    /// The mark of known device the client keeps, if any (E1-11).
    pub device_token: Option<String>,
}

/// Why the account was not deactivated. None of these changes anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeactivateAccountError {
    /// The account is gone or already deactivated, or the session is not an
    /// active one of that account: the client must log in again.
    InvalidSession,
    /// The person is the Owner of these organizations, by their names: they
    /// transfer the ownership first (E18-5).
    IsOwner(Vec<String>),
    WrongPassword,
    /// Too many attempts in a row to give the password (E1-11): none is
    /// checked until `retry_at`, not even the right one.
    TooManyAttempts {
        retry_at: Timestamp,
    },
    /// The account or one of its memberships changed in the meantime.
    Changed,
    Storage(StorageError),
    Security(SecurityError),
}

impl From<StorageError> for DeactivateAccountError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for DeactivateAccountError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a person deactivates their own account in the whole server
/// (E1-10, D103). They come back with [`super::ReactivateAccount`].
///
/// It asks for the password, so a session left open is not enough, with the
/// same limits as changing it (E1-11). Saving it ends every session,
/// personal token, one-time code and pending offer of ownership of the
/// account, for good: see [`Account::deactivate`].
///
/// The Owner of an organization transfers the ownership first. The save
/// checks it too: accepting an ownership at the same time either prevents
/// the deactivation or is refused.
pub struct DeactivateAccount<'a, A, O, S, R, L, K, H, T, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    sessions: &'a S,
    access_tokens: &'a R,
    attempts: &'a L,
    devices: &'a K,
    hasher: &'a H,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    throttle: LoginThrottlePolicy,
}

impl<'a, A, O, S, R, L, K, H, T, E, C, G> DeactivateAccount<'a, A, O, S, R, L, K, H, T, E, C, G>
where
    A: AccountRepository,
    O: OrganizationRepository,
    S: SessionRepository,
    R: AccessTokenRepository,
    L: LoginAttemptRepository,
    K: KnownDeviceRepository,
    H: PasswordHasher,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        sessions: &'a S,
        access_tokens: &'a R,
        attempts: &'a L,
        devices: &'a K,
        hasher: &'a H,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        throttle: LoginThrottlePolicy,
    ) -> Self {
        Self {
            accounts,
            organizations,
            sessions,
            access_tokens,
            attempts,
            devices,
            hasher,
            tokens,
            events,
            clock,
            ids,
            throttle,
        }
    }

    /// `actor` is the account that asks and `current_session` the session it
    /// asks from, both as [`super::Authenticate`] returns them.
    pub async fn execute(
        &self,
        actor: AccountId,
        current_session: SessionId,
        command: DeactivateAccountCommand,
    ) -> Result<(), DeactivateAccountError> {
        let now = self.clock.now();
        let account = self.accounts.find_by_id(actor).await?;
        let Some(mut account) = account.filter(Account::is_active) else {
            return Err(DeactivateAccountError::InvalidSession);
        };
        let sessions = self.sessions.list_by_account(actor).await?;
        let works = sessions.iter().any(|session| {
            session.id() == current_session
                && session.is_active(now)
                && session.credential_version() == account.credential_version()
        });
        // The local account has no password, nor sessions to get here with
        // (D63).
        let Some(password_hash) = account.password_hash().filter(|_| works) else {
            return Err(DeactivateAccountError::InvalidSession);
        };

        // Before the password, so nobody types it for nothing.
        let mut memberships = self.organizations.memberships_of(actor).await?;
        let owned: Vec<_> = memberships
            .iter()
            .filter(|member| member.role() == OrganizationRole::Owner)
            .map(OrganizationMember::organization_id)
            .collect();
        if !owned.is_empty() {
            return Err(self.is_owner(&owned).await?);
        }

        // Counted before the password is checked, as in a login.
        let counted = count_attempt(
            self.attempts,
            self.devices,
            self.tokens,
            &account,
            command.device_token.as_deref(),
            now,
            self.throttle,
        )
        .await?;
        let device = match counted {
            CountedAttempt::Allowed(device) => device,
            CountedAttempt::Locked { until } => {
                return Err(DeactivateAccountError::TooManyAttempts { retry_at: until });
            }
        };
        if !self.hasher.verify(&command.password, password_hash)? {
            return Err(DeactivateAccountError::WrongPassword);
        }
        start_count_again(self.attempts, self.devices, &account, device.as_ref(), now).await?;

        let event = match account.deactivate(self.ids.generate(), &mut memberships, now) {
            Ok(event) => event,
            Err(DeactivateViolation::IsOwner(owned)) => {
                return Err(self.is_owner(&owned).await?);
            }
            Err(DeactivateViolation::AlreadyDeactivated | DeactivateViolation::LocalAccount) => {
                return Err(DeactivateAccountError::InvalidSession);
            }
        };
        let outcome = self
            .accounts
            .save_activation(&account, &memberships, std::slice::from_ref(&event))
            .await?;
        match outcome {
            SaveOutcome::Saved => {}
            // The email does not change here, so its own save cannot find
            // it taken.
            SaveOutcome::Stale | SaveOutcome::EmailTaken => {
                return Err(DeactivateAccountError::Changed);
            }
        }
        self.announce(event).await;

        // The account is deactivated: from here on nothing is an error. No
        // session or token works any more, whatever happens now; closing
        // them leaves it written, so the lists say so when the person comes
        // back.
        self.close_sessions(actor, now).await;
        for member in &memberships {
            self.revoke_tokens(actor, member.organization_id(), now)
                .await;
        }
        Ok(())
    }

    async fn is_owner(
        &self,
        owned: &[OrganizationId],
    ) -> Result<DeactivateAccountError, StorageError> {
        let mut names = Vec::new();
        for organization in owned {
            if let Some(organization) = self.organizations.find_by_id(*organization).await? {
                names.push(organization.name().as_str().to_owned());
            }
        }
        names.sort();
        Ok(DeactivateAccountError::IsOwner(names))
    }

    /// Best effort. Read again, so one opened meanwhile is closed too.
    async fn close_sessions(&self, account: AccountId, now: Timestamp) {
        let sessions = self.sessions.list_by_account(account).await;
        for mut session in sessions.unwrap_or_default() {
            let Some(event) = session.revoke(self.ids.generate(), now) else {
                continue;
            };
            let saved = self
                .sessions
                .save(&session, std::slice::from_ref(&event))
                .await;
            if saved == Ok(SaveSessionOutcome::Saved) {
                self.announce(event).await;
            }
        }
    }

    /// Best effort.
    async fn revoke_tokens(
        &self,
        account: AccountId,
        organization: OrganizationId,
        now: Timestamp,
    ) {
        let tokens = self.access_tokens.list(account, organization).await;
        for mut token in tokens.unwrap_or_default() {
            let Some(event) = token.revoke(self.ids.generate(), now) else {
                continue;
            };
            if self.access_tokens.revoke(&token, &event).await == Ok(true) {
                self.announce(event).await;
            }
        }
    }

    /// Best effort: the event is already stored.
    async fn announce(&self, event: IdentityEvent) {
        let _ = self.events.publish(event).await;
    }
}
