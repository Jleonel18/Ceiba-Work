//! The code of a project (E3-5, D33): its admins see it and regenerate it,
//! and the members of its organization join it with it as `Member`.

use ceiba_kernel::{Clock, IdGenerator};

use super::open_project::OpenedProject;
use super::ports::{
    CodeGenerationError, EventPublisher, OrganizationAccess, ProjectCodeGenerator,
    ProjectRepository, StorageError,
};
use crate::domain::{AccountId, OrganizationId, ProjectCode};

/// Why the code of the project was not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewProjectCodeError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that key, or the actor is not a
    /// member of it: the same answer, so nobody learns which keys exist.
    NotFound,
    Storage(StorageError),
}

impl From<StorageError> for ViewProjectCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: an admin of the project reads its code to share it (E3-5).
pub struct ViewProjectCode<'a, P, O> {
    projects: &'a P,
    organizations: &'a O,
}

impl<'a, P, O> ViewProjectCode<'a, P, O>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    pub fn new(projects: &'a P, organizations: &'a O) -> Self {
        Self {
            projects,
            organizations,
        }
    }

    /// The code of the project of `organization` with `key` (any case, as
    /// in `ProjectKey`).
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        key: &str,
    ) -> Result<ProjectCode, ViewProjectCodeError> {
        // Red phase (BDD): signature only. The scenarios of E3-5 must fail here.
        let _ = (self.projects, self.organizations, actor, organization, key);
        todo!("show the project code: green iteration of E3-5")
    }
}

/// Why the code of the project was not regenerated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegenerateProjectCodeError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that key, or the actor is not a
    /// member of it: the same answer, so nobody learns which keys exist.
    NotFound,
    /// The project changed in the meantime; nothing was saved.
    Changed,
    CodeGeneration(CodeGenerationError),
    Storage(StorageError),
}

impl From<StorageError> for RegenerateProjectCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: an admin of the project gives it a new code; the previous one
/// stops working and nobody leaves the project (E3-5).
pub struct RegenerateProjectCode<'a, P, O, E, C, G, K> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    codes: &'a K,
}

impl<'a, P, O, E, C, G, K> RegenerateProjectCode<'a, P, O, E, C, G, K>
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

    /// `actor` regenerates the code of the project of `organization` with
    /// `key`, and gets the new one.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        key: &str,
    ) -> Result<ProjectCode, RegenerateProjectCodeError> {
        // Red phase (BDD): signature only. The scenarios of E3-5 must fail here.
        let _ = (
            self.projects,
            self.organizations,
            self.events,
            self.clock,
            self.ids,
            self.codes,
            actor,
            organization,
            key,
        );
        todo!("regenerate the project code: green iteration of E3-5")
    }
}

/// Why the actor did not join the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinProjectWithCodeError {
    /// The actor may not work in the organization: it does not belong to
    /// it, it was expelled or it is deactivated.
    NotAllowed,
    /// No project of the organization has that code: it does not exist, it
    /// is the code of a project of another organization, or it was
    /// regenerated. The same answer, so nobody learns which projects exist.
    WrongCode,
    /// The actor is already a member of the project, with whatever role.
    AlreadyMember,
    /// An admin of the project removed the actor from it (E3-1): only an
    /// admin can add them again.
    Removed,
    /// The project changed in the meantime; nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for JoinProjectWithCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member of an organization joins one of its projects with
/// the project's code, as `Member` (E3-5).
pub struct JoinProjectWithCode<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> JoinProjectWithCode<'a, P, O, E, C, G>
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

    /// `actor` joins the project of `organization` whose code is `code`, as
    /// a person types it (any case, with or without the hyphens).
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        code: &str,
    ) -> Result<OpenedProject, JoinProjectWithCodeError> {
        // Red phase (BDD): signature only. The scenarios of E3-5 must fail here.
        let _ = (
            self.projects,
            self.organizations,
            self.events,
            self.clock,
            self.ids,
            actor,
            organization,
            code,
        );
        todo!("join the project with its code: green iteration of E3-5")
    }
}
