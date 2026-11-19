use ceiba_kernel::{Clock, IdGenerator, Language};

use super::ports::{
    CodeGenerationError, CreateProjectOutcome, EventPublisher, OrganizationAccess,
    ProjectCodeGenerator, ProjectRepository, StorageError,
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
    /// The language the creator uses the interface in: the initial
    /// statuses of the template are named in it (D37).
    pub language: Language,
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
    /// No code for the project could be generated (E3-5).
    CodeGeneration(CodeGenerationError),
    Storage(StorageError),
}

/// How many codes are tried before giving up when the generated ones are
/// already taken. With 32^12 possible codes, a second try is already a
/// rarity.
pub(super) const CODE_ATTEMPTS: usize = 3;

/// The storage error when every generated code was taken.
pub(super) fn no_free_code() -> StorageError {
    StorageError {
        message: "every generated project code was already taken".to_owned(),
    }
}

impl From<StorageError> for CreateProjectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member of an organization creates a project in it from a
/// template and becomes its admin (E2-1). The project gets its code, with
/// which the members of the organization join it (E3-5).
pub struct CreateProject<'a, P, O, E, C, G, K> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    codes: &'a K,
}

impl<'a, P, O, E, C, G, K> CreateProject<'a, P, O, E, C, G, K>
where
    P: ProjectRepository,
    O: OrganizationAccess,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
    K: ProjectCodeGenerator,
{
    pub fn new(
        projects: &'a P,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        codes: &'a K,
    ) -> Self {
        Self {
            projects,
            organizations,
            events,
            clock,
            ids,
            codes,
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

        let project_id = ProjectId::new(self.ids.generate());
        let event_id = self.ids.generate();
        for _ in 0..CODE_ATTEMPTS {
            let code = self
                .codes
                .generate()
                .map_err(CreateProjectError::CodeGeneration)?;
            let (project, admin, event) = Project::create(
                project_id,
                event_id,
                organization,
                key.clone(),
                name.clone(),
                command.template,
                command.language,
                code,
                actor,
                standing.admission(),
                self.clock.now(),
            );
            let outcome = self
                .projects
                .save_new(&project, &admin, std::slice::from_ref(&event))
                .await?;
            match outcome {
                CreateProjectOutcome::Saved => {
                    // Best effort: the event is already stored.
                    let _ = self.events.publish(event).await;
                    return Ok(project);
                }
                CreateProjectOutcome::KeyTaken => return Err(CreateProjectError::KeyTaken),
                // Expelled, or readmitted, since its permission was checked.
                CreateProjectOutcome::NotInOrganization => {
                    return Err(CreateProjectError::NotAllowed);
                }
                CreateProjectOutcome::CodeTaken => {}
            }
        }
        Err(CreateProjectError::Storage(no_free_code()))
    }
}
