//! An admin changes the name, the key and the description of a project
//! (E2-4).

use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{Refusal, authorize};
use super::open_project::OpenedProject;
use super::ports::{
    EventPublisher, OrganizationAccess, ProjectRepository, SaveDetailsOutcome, StorageError,
};
use crate::domain::{
    AccountId, OrganizationId, ProjectAction, ProjectDescription, ProjectDescriptionViolation,
    ProjectDetails, ProjectId, ProjectKey, ProjectKeyViolation, ProjectName, ProjectNameViolation,
};

/// The project as the admin wants it, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditProjectCommand {
    pub name: String,
    pub key: String,
    /// Nothing but spaces is no description.
    pub description: String,
    /// The revision the admin read: a project that changed since then is
    /// not overwritten.
    pub revision: u32,
}

/// Why the project was not changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditProjectError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
    NotFound,
    Name(ProjectNameViolation),
    Key(ProjectKeyViolation),
    Description(ProjectDescriptionViolation),
    /// Another project of the organization has that key, or had it.
    KeyTaken,
    /// The project changed since the admin read it; nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for EditProjectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for EditProjectError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
    }
}

/// Use case: an admin of the project changes its name, its key and its
/// description. The key it had goes on working as an alias (D10).
pub struct EditProject<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> EditProject<'a, P, O, E, C, G>
where
    P: ProjectRepository,
    O: OrganizationAccess,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        projects: &'a P,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            projects,
            organizations,
            events,
            clock,
            ids,
        }
    }

    /// `actor` changes `project` of `organization`, and gets it as it is
    /// now. Sending what it already has changes nothing and is no error.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        command: EditProjectCommand,
    ) -> Result<OpenedProject, EditProjectError> {
        let (mut project, authority) = authorize(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
            ProjectAction::AdministerProject,
        )
        .await??;
        let details = ProjectDetails {
            name: ProjectName::new(&command.name).map_err(EditProjectError::Name)?,
            key: ProjectKey::new(&command.key).map_err(EditProjectError::Key)?,
            description: ProjectDescription::new(&command.description)
                .map_err(EditProjectError::Description)?,
        };
        if project.revision() != command.revision {
            return Err(EditProjectError::Changed);
        }
        let role = authority.role();
        let Some(event) = project.edit(details, actor, || self.ids.generate(), self.clock.now())
        else {
            return Ok(OpenedProject { project, role });
        };
        match self
            .projects
            .save_details(&project, std::slice::from_ref(&event), &authority)
            .await?
        {
            SaveDetailsOutcome::Saved => {
                // Best effort: the event is already stored.
                let _ = self.events.publish(event).await;
                Ok(OpenedProject { project, role })
            }
            SaveDetailsOutcome::Stale => Err(EditProjectError::Changed),
            SaveDetailsOutcome::KeyTaken => Err(EditProjectError::KeyTaken),
            // Expelled, or readmitted, while the change was in flight.
            SaveDetailsOutcome::AuthorityLost => Err(EditProjectError::NotAllowed),
        }
    }
}
