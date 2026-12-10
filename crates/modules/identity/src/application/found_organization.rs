use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, FoundingOutcome, OrganizationRepository, PasswordHasher, SecurityError,
    StorageError, TeamCodeGenerator,
};
use crate::domain::{
    Account, AccountId, Email, EmailViolation, Organization, OrganizationId, OrganizationName,
    OrganizationNameViolation, Password, PasswordPolicyViolation, Username, UsernameViolation,
};

/// Input of [`FoundOrganization`]: raw data as typed by the person.
pub struct FoundOrganizationCommand {
    pub username: String,
    /// Required (D8); it is not used to log in.
    pub email: String,
    pub password: String,
    pub organization_name: String,
}

/// The account and the organization that were just created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoundedOrganization {
    pub account_id: AccountId,
    pub organization_id: OrganizationId,
}

/// Why the organization was not founded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundOrganizationError {
    /// Registration is closed: the server already has an organization, so
    /// people join one with its team code (E1-2).
    RegistrationClosed,
    Username(UsernameViolation),
    /// Another account already has that username.
    UsernameTaken,
    Password(PasswordPolicyViolation),
    Email(EmailViolation),
    /// Another account already has that email.
    EmailTaken,
    OrganizationName(OrganizationNameViolation),
    Storage(StorageError),
    Security(SecurityError),
}

impl From<UsernameViolation> for FoundOrganizationError {
    fn from(violation: UsernameViolation) -> Self {
        Self::Username(violation)
    }
}

impl From<PasswordPolicyViolation> for FoundOrganizationError {
    fn from(violation: PasswordPolicyViolation) -> Self {
        Self::Password(violation)
    }
}

impl From<EmailViolation> for FoundOrganizationError {
    fn from(violation: EmailViolation) -> Self {
        Self::Email(violation)
    }
}

impl From<OrganizationNameViolation> for FoundOrganizationError {
    fn from(violation: OrganizationNameViolation) -> Self {
        Self::OrganizationName(violation)
    }
}

impl From<StorageError> for FoundOrganizationError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for FoundOrganizationError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: the first person of a new server creates their account and
/// their organization, and becomes its Owner (E1-1).
///
/// Registration is closed by default (D22): once the server has an
/// organization, nobody founds another one this way.
pub struct FoundOrganization<'a, O, H, E, C, G, T> {
    organizations: &'a O,
    hasher: &'a H,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    team_codes: &'a T,
}

impl<'a, O, H, E, C, G, T> FoundOrganization<'a, O, H, E, C, G, T>
where
    O: OrganizationRepository,
    H: PasswordHasher,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
    T: TeamCodeGenerator,
{
    pub fn new(
        organizations: &'a O,
        hasher: &'a H,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        team_codes: &'a T,
    ) -> Self {
        Self {
            organizations,
            hasher,
            events,
            clock,
            ids,
            team_codes,
        }
    }

    pub async fn execute(
        &self,
        command: FoundOrganizationCommand,
    ) -> Result<FoundedOrganization, FoundOrganizationError> {
        // Username, password, email and name of the organization, in that
        // order.
        let username = Username::new(&command.username)?;
        let password = Password::new(&command.password)?;
        let email = Email::new(&command.email)?;
        let name = OrganizationName::new(&command.organization_name)?;
        let password_hash = self.hasher.hash(&password)?;
        let team_code = self.team_codes.generate()?;
        let now = self.clock.now();

        let (account, registered) = Account::register(
            AccountId::new(self.ids.generate()),
            self.ids.generate(),
            username,
            email,
            password_hash,
            now,
        );
        let (organization, owner, founded) = Organization::found(
            OrganizationId::new(self.ids.generate()),
            self.ids.generate(),
            name,
            team_code,
            account.id(),
            now,
        );
        let events = [registered, founded];

        // The repository has the last word on whether this is the first
        // organization: of several at the same time, only one is.
        let outcome = self
            .organizations
            .save_founding(&account, &organization, &owner, &events)
            .await?;
        match outcome {
            FoundingOutcome::Saved => {}
            FoundingOutcome::NotFirst => return Err(FoundOrganizationError::RegistrationClosed),
            FoundingOutcome::UsernameTaken => return Err(FoundOrganizationError::UsernameTaken),
            FoundingOutcome::EmailTaken => return Err(FoundOrganizationError::EmailTaken),
        }
        // The events are already safe in storage. Telling the listeners is
        // best effort: failing here must not report as failed a founding
        // that did happen.
        for event in events {
            let _ = self.events.publish(event).await;
        }
        Ok(FoundedOrganization {
            account_id: account.id(),
            organization_id: organization.id(),
        })
    }
}
