use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AccountRepository, EventPublisher, PasswordHasher, SaveOutcome, SecurityError,
    SessionRepository, StorageError,
};
use crate::domain::{Account, AccountId, Password, PasswordPolicyViolation, ServerRole, Username};

/// Input of [`ResetPassword`]: raw data as typed by the admin.
pub struct ResetPasswordCommand {
    /// The account whose password is reset.
    pub username: String,
    /// The new password, which the admin hands to the person by other means.
    pub new_password: String,
}

/// Why the password was not reset. None of these stores the new password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetPasswordError {
    /// Only an active server admin resets passwords.
    NotServerAdmin,
    /// No account has that username.
    AccountNotFound,
    /// An admin changes their own password with `ChangePassword`, which asks
    /// for the current one.
    OwnAccount,
    /// The password of the account changed while this reset was running:
    /// this one was not applied.
    ChangedMeanwhile,
    Password(PasswordPolicyViolation),
    Storage(StorageError),
    Security(SecurityError),
}

impl From<PasswordPolicyViolation> for ResetPasswordError {
    fn from(violation: PasswordPolicyViolation) -> Self {
        Self::Password(violation)
    }
}

impl From<StorageError> for ResetPasswordError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for ResetPasswordError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a server admin sets a new password for another account, for
/// someone who forgot theirs (E1-6). There is no recovery by email yet (D8).
///
/// Every session of that account is closed: whoever used the old password
/// is left out, and the person logs in again with the new one.
pub struct ResetPassword<'a, A, S, H, E, C, G> {
    accounts: &'a A,
    sessions: &'a S,
    hasher: &'a H,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, S, H, E, C, G> ResetPassword<'a, A, S, H, E, C, G>
where
    A: AccountRepository,
    S: SessionRepository,
    H: PasswordHasher,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        accounts: &'a A,
        sessions: &'a S,
        hasher: &'a H,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            sessions,
            hasher,
            events,
            clock,
            ids,
        }
    }

    /// `actor` is the admin that asks.
    pub async fn execute(
        &self,
        actor: AccountId,
        command: ResetPasswordCommand,
    ) -> Result<(), ResetPasswordError> {
        let is_admin = self
            .accounts
            .find_by_id(actor)
            .await?
            .is_some_and(|admin| admin.is_active() && admin.server_role() == ServerRole::Admin);
        if !is_admin {
            return Err(ResetPasswordError::NotServerAdmin);
        }

        let mut account = self.account_named(&command.username).await?;
        if account.id() == actor {
            return Err(ResetPasswordError::OwnAccount);
        }
        let new_hash = self.hasher.hash(&Password::new(&command.new_password)?)?;
        let now = self.clock.now();

        // As when changing a password (D21): the sessions first, then the
        // account. A failure halfway leaves the old password with the
        // sessions closed, never the new password with old sessions open.
        // Sessions started meanwhile carry the old credential version and
        // never work once the account is saved.
        for mut session in self.sessions.list_by_account(account.id()).await? {
            if let Some(event) = session.revoke(self.ids.generate(), now) {
                self.sessions
                    .save(&session, std::slice::from_ref(&event))
                    .await?;
                // Best effort: the event is already stored.
                let _ = self.events.publish(event).await;
            }
        }

        let event = account.reset_password(self.ids.generate(), new_hash, actor, now);
        let outcome = self
            .accounts
            .save(&account, std::slice::from_ref(&event))
            .await?;
        match outcome {
            SaveOutcome::Saved => {}
            SaveOutcome::Stale => return Err(ResetPasswordError::ChangedMeanwhile),
            // Username and email do not change here, so its own save cannot
            // find them taken.
            SaveOutcome::UsernameTaken | SaveOutcome::EmailTaken => {
                return Err(ResetPasswordError::Storage(StorageError {
                    message: "the account could not be saved".to_owned(),
                }));
            }
        }
        let _ = self.events.publish(event).await;
        Ok(())
    }

    async fn account_named(&self, username: &str) -> Result<Account, ResetPasswordError> {
        // A text that breaks the username rules cannot be anybody's.
        let Ok(username) = Username::new(username) else {
            return Err(ResetPasswordError::AccountNotFound);
        };
        self.accounts
            .find_by_username(&username)
            .await?
            .ok_or(ResetPasswordError::AccountNotFound)
    }
}
