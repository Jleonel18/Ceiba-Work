use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, OrganizationRepository, PasswordHasher, RegisterMemberOutcome, SecurityError,
    StorageError,
};
use crate::domain::{
    Account, AccountId, Email, EmailViolation, Organization, Password, PasswordPolicyViolation,
    TeamCode, Username, UsernameViolation,
};

/// Input of [`RegisterWithTeamCode`]: raw data as typed by the person.
pub struct RegisterWithTeamCodeCommand {
    pub team_code: String,
    pub username: String,
    /// Required (D8); it is not used to log in.
    pub email: String,
    pub password: String,
}

/// Why the registration was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterWithTeamCodeError {
    /// No organization of this server has that team code.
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

impl From<UsernameViolation> for RegisterWithTeamCodeError {
    fn from(violation: UsernameViolation) -> Self {
        Self::Username(violation)
    }
}

impl From<PasswordPolicyViolation> for RegisterWithTeamCodeError {
    fn from(violation: PasswordPolicyViolation) -> Self {
        Self::Password(violation)
    }
}

impl From<EmailViolation> for RegisterWithTeamCodeError {
    fn from(violation: EmailViolation) -> Self {
        Self::Email(violation)
    }
}

impl From<StorageError> for RegisterWithTeamCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for RegisterWithTeamCodeError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: a person creates their account with the team code of an
/// organization and joins it as a Member (E1-2). Account and membership are
/// stored together.
pub struct RegisterWithTeamCode<'a, O, H, E, C, G> {
    organizations: &'a O,
    hasher: &'a H,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, O, H, E, C, G> RegisterWithTeamCode<'a, O, H, E, C, G>
where
    O: OrganizationRepository,
    H: PasswordHasher,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        organizations: &'a O,
        hasher: &'a H,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            organizations,
            hasher,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        command: RegisterWithTeamCodeCommand,
    ) -> Result<AccountId, RegisterWithTeamCodeError> {
        // The team code goes first: without it nobody learns anything else,
        // not even whether a username or an email exists.
        let (organization, team_code) = self.organization_of(&command.team_code).await?;

        let username = Username::new(&command.username)?;
        let password = Password::new(&command.password)?;
        let email = Email::new(&command.email)?;
        let password_hash = self.hasher.hash(&password)?;
        let now = self.clock.now();

        let (account, registered) = Account::register(
            AccountId::new(self.ids.generate()),
            self.ids.generate(),
            username,
            email,
            password_hash,
            now,
        );
        let (member, joined) = organization
            .admit_with_code(&team_code, account.id(), self.ids.generate(), now)
            .map_err(|_| RegisterWithTeamCodeError::InvalidTeamCode)?;
        let events = [registered, joined];

        let outcome = self
            .organizations
            .register_member(&account, &member, &team_code, &events)
            .await?;
        match outcome {
            RegisterMemberOutcome::Saved => {}
            RegisterMemberOutcome::UsernameTaken => {
                return Err(RegisterWithTeamCodeError::UsernameTaken);
            }
            RegisterMemberOutcome::EmailTaken => {
                return Err(RegisterWithTeamCodeError::EmailTaken);
            }
            // Regenerated after it was read: the code no longer admits.
            RegisterMemberOutcome::TeamCodeReplaced => {
                return Err(RegisterWithTeamCodeError::InvalidTeamCode);
            }
        }
        // Best effort: the events are already stored.
        for event in events {
            let _ = self.events.publish(event).await;
        }
        Ok(account.id())
    }

    /// The organization the code belongs to, and the code as given.
    async fn organization_of(
        &self,
        given: &str,
    ) -> Result<(Organization, TeamCode), RegisterWithTeamCodeError> {
        let team_code =
            TeamCode::parse(given).map_err(|_| RegisterWithTeamCodeError::InvalidTeamCode)?;
        let organization = self.organizations.find_by_team_code(&team_code).await?;
        let organization = organization.ok_or(RegisterWithTeamCodeError::InvalidTeamCode)?;
        Ok((organization, team_code))
    }
}
