use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AccountRepository, EventPublisher, PasswordHasher, SaveFirstOutcome, StorageError,
};
use crate::domain::{
    Account, AccountId, Password, PasswordPolicyViolation, ServerRole, Username, UsernameViolation,
};

/// Input of [`RegisterAccount`]: raw data as typed by the person.
pub struct RegisterAccountCommand {
    pub username: String,
    pub password: String,
    /// Not needed for the first account of a new server (E1-1).
    pub team_code: Option<String>,
}

/// Why a registration was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterAccountError {
    /// Only the first person of a new server registers without a team code.
    TeamCodeRequired,
    Username(UsernameViolation),
    Password(PasswordPolicyViolation),
    Storage(StorageError),
}

impl From<UsernameViolation> for RegisterAccountError {
    fn from(violation: UsernameViolation) -> Self {
        Self::Username(violation)
    }
}

impl From<PasswordPolicyViolation> for RegisterAccountError {
    fn from(violation: PasswordPolicyViolation) -> Self {
        Self::Password(violation)
    }
}

impl From<StorageError> for RegisterAccountError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a person creates their own account (E1-1).
pub struct RegisterAccount<'a, A, H, E, C, G> {
    accounts: &'a A,
    hasher: &'a H,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, H, E, C, G> RegisterAccount<'a, A, H, E, C, G>
where
    A: AccountRepository,
    H: PasswordHasher,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(accounts: &'a A, hasher: &'a H, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            accounts,
            hasher,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        command: RegisterAccountCommand,
    ) -> Result<(), RegisterAccountError> {
        // The first account of a new server needs no team code and becomes
        // its admin. Registering with a team code arrives with E1-2.
        //
        // This count is only an early exit that spares hashing a password
        // for nothing; it can be stale, so `save_first` below has the last
        // word.
        if self.accounts.count().await? > 0 {
            return Err(RegisterAccountError::TeamCodeRequired);
        }

        let username = Username::new(&command.username)?;
        let password = Password::new(&command.password)?;
        let (account, event) = Account::register(
            AccountId::new(self.ids.generate()),
            self.ids.generate(),
            username,
            self.hasher.hash(&password),
            ServerRole::Admin,
            self.clock.now(),
        );

        // Account and event are stored together or not at all.
        let outcome = self
            .accounts
            .save_first(&account, std::slice::from_ref(&event))
            .await?;
        if outcome == SaveFirstOutcome::NotFirst {
            return Err(RegisterAccountError::TeamCodeRequired);
        }

        // The event is already safe in storage. Telling the listeners is
        // best effort: failing here must not report as failed a registration
        // that did happen.
        let _ = self.events.publish(event).await;
        Ok(())
    }
}
