use ceiba_kernel::{Clock, IdGenerator};

use super::log_in::{LogIn, LogInCommand, LogInError, LoggedIn};
use super::ports::{
    AccountRepository, EventPublisher, KnownDeviceRepository, LoginAttemptRepository,
    OrganizationRepository, PasswordHasher, SaveOutcome, SessionRepository, SessionTokens,
    StorageError,
};

/// Why an account was not reactivated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReactivateAccountError {
    /// As logging in, with the same answers and the same limits (E1-11).
    LogIn(LogInError),
    /// The account or one of its memberships changed in the meantime, for
    /// example because it was reactivated from another device. Nothing was
    /// saved.
    Changed,
}

impl From<LogInError> for ReactivateAccountError {
    fn from(error: LogInError) -> Self {
        Self::LogIn(error)
    }
}

impl From<StorageError> for ReactivateAccountError {
    fn from(error: StorageError) -> Self {
        Self::LogIn(error.into())
    }
}

/// Use case: whoever deactivated their account comes back with their
/// username and password, and gets a session (E1-10, D103).
///
/// Everything else is as they left it: their organizations, with their role
/// in each one, and their projects. Whoever was expelled from an
/// organization meanwhile stays expelled. On an account that is already
/// active it is a login.
pub struct ReactivateAccount<'a, A, O, S, L, K, H, T, E, C, G> {
    log_in: LogIn<'a, A, S, L, K, H, T, E, C, G>,
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, S, L, K, H, T, E, C, G> ReactivateAccount<'a, A, O, S, L, K, H, T, E, C, G>
where
    A: AccountRepository,
    O: OrganizationRepository,
    S: SessionRepository,
    L: LoginAttemptRepository,
    K: KnownDeviceRepository,
    H: PasswordHasher,
    T: SessionTokens,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator + Sync,
{
    /// `log_in` checks the password and starts the session.
    pub fn new(
        log_in: LogIn<'a, A, S, L, K, H, T, E, C, G>,
        accounts: &'a A,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            log_in,
            accounts,
            organizations,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(&self, command: LogInCommand) -> Result<LoggedIn, ReactivateAccountError> {
        let mut checked = self.log_in.check_password(&command).await?;
        let account = &mut checked.account;
        let mut memberships = self.organizations.memberships_of(account.id()).await?;
        let event = account.reactivate(self.ids.generate(), &mut memberships, self.clock.now());
        if let Some(event) = event {
            let outcome = self
                .accounts
                .save_activation(account, &memberships, std::slice::from_ref(&event))
                .await?;
            match outcome {
                SaveOutcome::Saved => {}
                // The email does not change here, so its own save cannot
                // find it taken.
                SaveOutcome::Stale | SaveOutcome::EmailTaken => {
                    return Err(ReactivateAccountError::Changed);
                }
            }
            // Best effort: the event is already stored.
            let _ = self.events.publish(event).await;
        }
        let device = command.device.as_deref();
        Ok(self.log_in.start_session(checked, device).await?)
    }
}
