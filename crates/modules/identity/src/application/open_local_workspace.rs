use ceiba_kernel::{Clock, IdGenerator};

use super::FoundedOrganization;
use super::ports::{
    EventPublisher, FoundingOutcome, OrganizationRepository, SecurityError, StorageError,
    TeamCodeGenerator,
};
use crate::domain::{
    Account, AccountId, Organization, OrganizationId, OrganizationName, OrganizationNameViolation,
    Username, UsernameViolation,
};

/// Input of [`OpenLocalWorkspace`]: raw data as typed by the person on the
/// first launch of the desktop.
pub struct OpenLocalWorkspaceCommand {
    pub username: String,
    pub organization_name: String,
}

/// Why the local workspace was not opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenLocalWorkspaceError {
    /// The workspace already has its account and organization: it is opened
    /// only once.
    AlreadyOpen,
    Username(UsernameViolation),
    OrganizationName(OrganizationNameViolation),
    Storage(StorageError),
    Security(SecurityError),
}

impl From<UsernameViolation> for OpenLocalWorkspaceError {
    fn from(violation: UsernameViolation) -> Self {
        Self::Username(violation)
    }
}

impl From<OrganizationNameViolation> for OpenLocalWorkspaceError {
    fn from(violation: OrganizationNameViolation) -> Self {
        Self::OrganizationName(violation)
    }
}

impl From<StorageError> for OpenLocalWorkspaceError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SecurityError> for OpenLocalWorkspaceError {
    fn from(error: SecurityError) -> Self {
        Self::Security(error)
    }
}

/// Use case: on the first launch of the desktop in local mode, the person
/// gets the local account and its organization, of which it is Owner
/// (E13-1, D63). There is no email or password: in local mode nobody logs
/// in.
///
/// It is saved as the founding of a server is (E1-1): the repository has the
/// last word on whether this is the first organization, so the workspace is
/// opened only once, even if two launches race.
///
/// The organization keeps a generated team code, never shown or used, so
/// the schema is the same on both engines.
pub struct OpenLocalWorkspace<'a, O, E, C, G, T> {
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    team_codes: &'a T,
}

impl<'a, O, E, C, G, T> OpenLocalWorkspace<'a, O, E, C, G, T>
where
    O: OrganizationRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
    T: TeamCodeGenerator,
{
    pub fn new(
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        team_codes: &'a T,
    ) -> Self {
        Self {
            organizations,
            events,
            clock,
            ids,
            team_codes,
        }
    }

    pub async fn execute(
        &self,
        command: OpenLocalWorkspaceCommand,
    ) -> Result<FoundedOrganization, OpenLocalWorkspaceError> {
        // Username, then name of the organization, as when founding.
        let username = Username::new(&command.username)?;
        let name = OrganizationName::new(&command.organization_name)?;
        let team_code = self.team_codes.generate()?;
        let now = self.clock.now();

        let (account, registered) = Account::local(
            AccountId::new(self.ids.generate()),
            self.ids.generate(),
            username,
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

        let outcome = self
            .organizations
            .save_founding(&account, &organization, &owner, &events)
            .await?;
        match outcome {
            FoundingOutcome::Saved => {}
            // With an account already there the workspace is open, whoever
            // has the username or the email: those can only clash with an
            // account that exists, and then this is not the first.
            FoundingOutcome::NotFirst
            | FoundingOutcome::UsernameTaken
            | FoundingOutcome::EmailTaken => return Err(OpenLocalWorkspaceError::AlreadyOpen),
        }
        // The events are already safe in storage; telling the listeners is
        // best effort, as when founding.
        for event in events {
            let _ = self.events.publish(event).await;
        }
        Ok(FoundedOrganization {
            account_id: account.id(),
            organization_id: organization.id(),
        })
    }
}
