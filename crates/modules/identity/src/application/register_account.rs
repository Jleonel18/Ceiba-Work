use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AccountRepository, EventPublisher, PasswordHasher, SaveFirstOutcome, SaveOutcome,
    SecurityError, StorageError, TeamCodeGenerator,
};
use crate::domain::{
    Account, AccountId, Email, EmailViolation, IdentityEvent, Password, PasswordPolicyViolation,
    ServerRole, TeamCode, Username, UsernameViolation,
};

/// Input of [`RegisterAccount`]: raw data as typed by the person.
pub struct RegisterAccountCommand {
    pub username: String,
    /// Required (D8); it is not used to log in.
    pub email: String,
    pub password: String,
    /// Not needed for the first account of a new server (E1-1); required
    /// from then on (E1-2).
    pub team_code: Option<String>,
}

/// Why a registration was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterAccountError {
    /// Only the first person of a new server registers without a team code.
    TeamCodeRequired,
    /// The team code is not the one of the server.
    InvalidTeamCode,
    Username(UsernameViolation),
    /// Another account already has that username.
    UsernameTaken,
    Password(PasswordPolicyViolation),
    Email(EmailViolation),
    /// Another account already has that email.
    EmailTaken,
    Storage(StorageError),
    Security(SecurityError),
}

impl From<UsernameViolation> for RegisterAccountError {
    fn from(violation: UsernameViolation) -> Self {
        Self::Username(violation)
    }
}

impl From<EmailViolation> for RegisterAccountError {
    fn from(violation: EmailViolation) -> Self {
        Self::Email(violation)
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

impl From<SecurityError> for RegisterAccountError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a person creates their own account.
///
/// The first person of a new server needs no team code and becomes its admin
/// (E1-1); everyone after needs the team code and becomes a user (E1-2).
pub struct RegisterAccount<'a, A, H, E, C, G, T> {
    accounts: &'a A,
    hasher: &'a H,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    team_codes: &'a T,
}

impl<'a, A, H, E, C, G, T> RegisterAccount<'a, A, H, E, C, G, T>
where
    A: AccountRepository,
    H: PasswordHasher,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
    T: TeamCodeGenerator,
{
    pub fn new(
        accounts: &'a A,
        hasher: &'a H,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        team_codes: &'a T,
    ) -> Self {
        Self {
            accounts,
            hasher,
            events,
            clock,
            ids,
            team_codes,
        }
    }

    pub async fn execute(
        &self,
        command: RegisterAccountCommand,
    ) -> Result<(), RegisterAccountError> {
        // This count only chooses the path to try first; it can be stale, so
        // `save_first` has the last word on who the first account is.
        if self.accounts.count().await? == 0 {
            // A new server: any team code sent is ignored, there is none yet.
            let (account, event) = self.new_account(&command, ServerRole::Admin)?;
            let team_code = self.team_codes.generate()?;
            // Account, team code and event are stored together or not at all.
            let outcome = self
                .accounts
                .save_first(&account, &team_code, std::slice::from_ref(&event))
                .await?;
            if outcome == SaveFirstOutcome::Saved {
                self.announce(event).await;
                return Ok(());
            }
            // Someone else became the first account in the meantime: this
            // person registers like everyone after, with the team code.
        }

        // The team code goes first: without it nobody learns anything else,
        // not even whether a username exists.
        let given = command
            .team_code
            .as_deref()
            .ok_or(RegisterAccountError::TeamCodeRequired)?;
        self.check_team_code(given).await?;

        let (account, event) = self.new_account(&command, ServerRole::User)?;
        let outcome = self
            .accounts
            .save(&account, std::slice::from_ref(&event))
            .await?;
        match outcome {
            SaveOutcome::Saved => {}
            SaveOutcome::UsernameTaken => return Err(RegisterAccountError::UsernameTaken),
            SaveOutcome::EmailTaken => return Err(RegisterAccountError::EmailTaken),
            // A brand-new account has no older copy to be behind of.
            SaveOutcome::Stale => {
                return Err(RegisterAccountError::Storage(StorageError {
                    message: "the new account could not be saved".to_owned(),
                }));
            }
        }
        self.announce(event).await;
        Ok(())
    }

    /// Validates username, password and email, in that order, and builds the
    /// account, not saved yet.
    fn new_account(
        &self,
        command: &RegisterAccountCommand,
        server_role: ServerRole,
    ) -> Result<(Account, IdentityEvent), RegisterAccountError> {
        let username = Username::new(&command.username)?;
        let password = Password::new(&command.password)?;
        let email = Email::new(&command.email)?;
        let password_hash = self.hasher.hash(&password)?;
        Ok(Account::register(
            AccountId::new(self.ids.generate()),
            self.ids.generate(),
            username,
            email,
            password_hash,
            server_role,
            self.clock.now(),
        ))
    }

    async fn check_team_code(&self, given: &str) -> Result<(), RegisterAccountError> {
        let given = TeamCode::parse(given).map_err(|_| RegisterAccountError::InvalidTeamCode)?;
        match self.accounts.team_code().await? {
            Some(team_code) if team_code.matches(&given) => Ok(()),
            _ => Err(RegisterAccountError::InvalidTeamCode),
        }
    }

    /// The event is already safe in storage. Telling the listeners is best
    /// effort: failing here must not report as failed a registration that
    /// did happen.
    async fn announce(&self, event: IdentityEvent) {
        let _ = self.events.publish(event).await;
    }
}
