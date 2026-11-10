use super::ports::{AccountRepository, EventPublisher, PasswordHasher, StorageError};
use crate::domain::PasswordPolicyViolation;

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
    Password(PasswordPolicyViolation),
    Storage(StorageError),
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
        // Red phase (BDD): signature only. The scenarios of E1-1 must fail here.
        let _ = (self.accounts, self.hasher, self.events, command);
        todo!("register the account: green iteration of E1-1")
    }
}
