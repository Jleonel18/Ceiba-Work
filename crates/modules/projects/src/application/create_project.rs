use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    CreateProjectOutcome, EventPublisher, OrganizationAccess, ProjectRepository, StorageError,
};
use super::standing::refresh_standing;
use crate::domain::{
    AccountId, OrganizationId, Project, ProjectId, ProjectKey, ProjectKeyViolation, ProjectName,
    ProjectNameViolation, ProjectTemplate,
};

/// What the creator types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateProjectCommand {
    pub name: String,
    pub key: String,
    pub template: ProjectTemplate,
}

/// Why the project was not created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateProjectError {
    /// The actor may not create projects in the organization: it is not an
    /// active member of it, or it was expelled. Checked first, so a refused
    /// actor learns nothing about the name or the key.
    NotAllowed,
    Name(ProjectNameViolation),
    Key(ProjectKeyViolation),
    /// Another project of the organization already has that key.
    KeyTaken,
    Storage(StorageError),
}

impl From<StorageError> for CreateProjectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member of an organization creates a project in it from a
/// template and becomes its admin (E2-1).
pub struct CreateProject<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> CreateProject<'a, P, O, E, C, G>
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

    /// `actor` creates the project in `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        command: CreateProjectCommand,
    ) -> Result<Project, CreateProjectError> {
        if !self
            .organizations
            .may_create_projects(actor, organization)
            .await?
        {
            return Err(CreateProjectError::NotAllowed);
        }
        let name = ProjectName::new(&command.name).map_err(CreateProjectError::Name)?;
        let key = ProjectKey::new(&command.key).map_err(CreateProjectError::Key)?;
        // The creator's admin membership is granted within its current
        // admission in the organization, and the save checks it against
        // this module's copy (D25).
        let standing =
            refresh_standing(self.projects, self.organizations, actor, organization).await?;

        let (project, admin, event) = Project::create(
            ProjectId::new(self.ids.generate()),
            self.ids.generate(),
            organization,
            key,
            name,
            command.template,
            actor,
            standing.admission(),
            self.clock.now(),
        );
        let outcome = self
            .projects
            .save_new(&project, &admin, std::slice::from_ref(&event))
            .await?;
        match outcome {
            CreateProjectOutcome::Saved => {}
            CreateProjectOutcome::KeyTaken => return Err(CreateProjectError::KeyTaken),
            // Expelled, or readmitted, since its permission was checked.
            CreateProjectOutcome::NotInOrganization => return Err(CreateProjectError::NotAllowed),
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(event).await;
        Ok(project)
    }
}
