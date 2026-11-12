use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::ports::{
    AccountRepository, EventPublisher, PasswordHasher, PasswordResetRepository, SaveOutcome,
    SaveSessionOutcome, SecurityError, SessionRepository, SessionTokens, StorageError,
};
use crate::domain::{
    Account, AccountId, IdentityEvent, Password, PasswordPolicyViolation, PasswordReset,
    PasswordResetId, ServerRole, SessionToken, Username,
};

/// A code that was just issued. The code is handed out only here: the admin
/// passes it on to the person, who uses it with [`CompletePasswordReset`].
pub struct IssuedPasswordReset {
    pub code: SessionToken,
    pub expires_at: Timestamp,
}

/// Why no code was issued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssuePasswordResetError {
    /// Only an active server admin issues codes.
    NotServerAdmin,
    /// No account has that username.
    AccountNotFound,
    /// An admin changes their own password with `ChangePassword`, which asks
    /// for the current one.
    OwnAccount,
    /// The account is deactivated: a code would not work for it.
    AccountDeactivated,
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

/// Use case: a server admin issues a one-time code for a person who forgot
/// their password, so they choose a new one themselves (E1-6). The admin
/// never learns the new password.
///
/// Issuing a code changes nothing else: the current password and sessions
/// keep working until the code is used.
pub struct IssuePasswordReset<'a, A, R, T, E, C, G> {
    accounts: &'a A,
    resets: &'a R,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, R, T, E, C, G> IssuePasswordReset<'a, A, R, T, E, C, G>
where
    A: AccountRepository,
    R: PasswordResetRepository,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        accounts: &'a A,
        resets: &'a R,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            resets,
            tokens,
            events,
            clock,
            ids,
        }
    }

    /// `actor` is the admin that asks; `username`, the account the code is
    /// for.
    pub async fn execute(
        &self,
        actor: AccountId,
        username: &str,
    ) -> Result<IssuedPasswordReset, IssuePasswordResetError> {
        let is_admin = self
            .accounts
            .find_by_id(actor)
            .await?
            .is_some_and(|admin| admin.is_active() && admin.server_role() == ServerRole::Admin);
        if !is_admin {
            return Err(IssuePasswordResetError::NotServerAdmin);
        }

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
            account.credential_version(),
            self.clock.now(),
        );
        self.resets
            .save(&reset, std::slice::from_ref(&event))
            .await?;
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
    /// or the account is deactivated: the same answer for all, so nobody
    /// learns which codes exist. The person asks the admin for a new one.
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
/// code an admin issued (E1-6). Every session of the account is closed, as
/// when changing the password; the person then logs in with the new one.
pub struct CompletePasswordReset<'a, A, R, S, H, T, E, C, G> {
    accounts: &'a A,
    resets: &'a R,
    sessions: &'a S,
    hasher: &'a H,
    tokens: &'a T,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, R, S, H, T, E, C, G> CompletePasswordReset<'a, A, R, S, H, T, E, C, G>
where
    A: AccountRepository,
    R: PasswordResetRepository,
    S: SessionRepository,
    H: PasswordHasher,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        accounts: &'a A,
        resets: &'a R,
        sessions: &'a S,
        hasher: &'a H,
        tokens: &'a T,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            resets,
            sessions,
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
        let (mut reset, mut account) = self.working_code(&command.code, now).await?;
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
            .save(&account, std::slice::from_ref(&event))
            .await?;
        match outcome {
            SaveOutcome::Saved => {}
            // The password changed since the code was read: the code no
            // longer works, and this use of it did not happen.
            SaveOutcome::Stale => return Err(CompletePasswordResetError::InvalidCode),
            // The username does not change here, so its own save cannot
            // find it taken.
            _ => {
                return Err(CompletePasswordResetError::Storage(StorageError {
                    message: "the account could not be saved".to_owned(),
                }));
            }
        }
        self.announce(event).await;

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
    ) -> Result<(PasswordReset, Account), CompletePasswordResetError> {
        let reset = self
            .resets
            .find_by_token_hash(&self.tokens.hash(code))
            .await?;
        let Some(reset) = reset else {
            return Err(CompletePasswordResetError::InvalidCode);
        };
        let account = self.accounts.find_by_id(reset.account_id()).await?;
        match account {
            Some(account)
                if account.is_active() && reset.works(account.credential_version(), now) =>
            {
                Ok((reset, account))
            }
            _ => Err(CompletePasswordResetError::InvalidCode),
        }
    }

    /// Best effort: the event is already stored.
    async fn announce(&self, event: IdentityEvent) {
        let _ = self.events.publish(event).await;
    }
}
