use super::ports::{AccountRepository, EventPublisher, PasswordHasher, StorageError};
use crate::domain::{
    Account, Password, PasswordPolicyViolation, ServerRole, Username, UsernameViolation,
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
pub struct RegisterAccount<'a, A, H, E> {
    accounts: &'a A,
    hasher: &'a H,
    events: &'a E,
}

impl<'a, A, H, E> RegisterAccount<'a, A, H, E>
where
    A: AccountRepository,
    H: PasswordHasher,
    E: EventPublisher,
{
    pub fn new(accounts: &'a A, hasher: &'a H, events: &'a E) -> Self {
        Self {
            accounts,
            hasher,
            events,
        }
    }

    pub async fn execute(
        &self,
        command: RegisterAccountCommand,
    ) -> Result<(), RegisterAccountError> {
        // The first account of a new server needs no team code and becomes
        // its admin. Registering with a team code arrives with E1-2.
        let is_first_account = self.accounts.count().await? == 0;
        if !is_first_account {
            return Err(RegisterAccountError::TeamCodeRequired);
        }

        let username = Username::new(&command.username)?;
        let password = Password::new(&command.password)?;
        let (account, event) =
            Account::register(username, self.hasher.hash(&password), ServerRole::Admin);

        self.accounts.save(&account).await?;
        self.events.publish(event).await?;
        Ok(())
    }
}
