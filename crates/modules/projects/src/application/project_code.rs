//! The code of a project (E3-5, D33): its admins see it and regenerate it,
//! and the members of its organization join it with it as `Member`.

use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{Refusal, authorize};
use super::create_project::{CODE_ATTEMPTS, no_free_code};
use super::manage_members::save_and_publish;
use super::open_project::OpenedProject;
use super::ports::{
    CodeGenerationError, EventPublisher, OrganizationAccess, ProjectCodeGenerator,
    ProjectRepository, SaveCodeOutcome, SaveMembersOutcome, StorageError,
};
use super::standing::refresh_standing;
use crate::domain::{
    AccountId, MembersViolation, OrganizationId, ProjectAction, ProjectCode, ProjectId, Role,
};

/// How many times joining reads the project again when its members changed
/// in the meantime, before giving up.
const JOIN_ATTEMPTS: usize = 3;

/// Why the code of the project was not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewProjectCodeError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
    NotFound,
    Storage(StorageError),
}

impl From<StorageError> for ViewProjectCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for ViewProjectCodeError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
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

    /// The code of `project` of `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ProjectCode, ViewProjectCodeError> {
        // Only those who manage the members may share the way in.
        let (project, membership) = authorize(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
            ProjectAction::ManageMembers,
        )
        .await??;
        // Asked again after the project was read: an expulsion saved before
        // the code was read must not let it out.
        let standing = self.organizations.standing(actor, organization).await?;
        if !membership.is_valid_under(&standing) {
            return Err(ViewProjectCodeError::NotAllowed);
        }
        Ok(project.code().clone())
    }
}

/// Why the code of the project was not regenerated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegenerateProjectCodeError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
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

impl From<Refusal> for RegenerateProjectCodeError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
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

    /// `actor` regenerates the code of `project` of `organization`, and gets
    /// the new one.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ProjectCode, RegenerateProjectCodeError> {
        let (project, authority) = authorize(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
            ProjectAction::ManageMembers,
        )
        .await??;
        for _ in 0..CODE_ATTEMPTS {
            let code = self
                .codes
                .generate()
                .map_err(RegenerateProjectCodeError::CodeGeneration)?;
            // The old code must stop working: never keep it.
            if code.matches(project.code()) {
                continue;
            }
            let mut changed = project.clone();
            let event = changed.regenerate_code(code, actor, self.ids.generate(), self.clock.now());
            match self
                .projects
                .save_code(&changed, std::slice::from_ref(&event), &authority)
                .await?
            {
                SaveCodeOutcome::Saved => {
                    // Best effort: the event is already stored.
                    let _ = self.events.publish(event).await;
                    return Ok(changed.code().clone());
                }
                SaveCodeOutcome::CodeTaken => {}
                SaveCodeOutcome::Stale => return Err(RegenerateProjectCodeError::Changed),
                // Expelled, or readmitted, while the change was in flight.
                SaveCodeOutcome::AuthorityLost => {
                    return Err(RegenerateProjectCodeError::NotAllowed);
                }
            }
        }
        Err(RegenerateProjectCodeError::Storage(no_free_code()))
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
    /// The project kept changing while the actor tried to join, even after
    /// reading it again; nothing was saved.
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
        for _ in 0..JOIN_ATTEMPTS {
            // The freshest answer of the identity module, kept in this
            // module's copy; the save checks the copy atomically (D25).
            let standing =
                refresh_standing(self.projects, self.organizations, actor, organization).await?;
            if !standing.may_work() {
                return Err(JoinProjectWithCodeError::NotAllowed);
            }
            // A code of a project of another organization is no code here.
            let Some(mut project) = (match ProjectCode::parse(code) {
                Ok(code) => self.projects.find_by_code(&code).await?,
                Err(_) => None,
            })
            .filter(|project| project.organization_id() == organization) else {
                return Err(JoinProjectWithCodeError::WrongCode);
            };
            let members = self.projects.find_memberships(project.id()).await?;
            let removed_by_admin = self
                .projects
                .was_removed_by_admin(project.id(), actor)
                .await?;
            let update = project
                .join_with_code(
                    &members,
                    &standing,
                    removed_by_admin,
                    || self.ids.generate(),
                    self.clock.now(),
                )
                .map_err(|violation| match violation {
                    MembersViolation::NotInOrganization => JoinProjectWithCodeError::NotAllowed,
                    MembersViolation::AlreadyMember => JoinProjectWithCodeError::AlreadyMember,
                    MembersViolation::RemovedByAdmin => JoinProjectWithCodeError::Removed,
                    // Joining needs no member, removes no admin, revokes
                    // nothing and gives nobody a role.
                    MembersViolation::NotMember
                    | MembersViolation::LastAdmin
                    | MembersViolation::StillValid
                    | MembersViolation::SameRole => JoinProjectWithCodeError::Changed,
                })?;
            // The actor acts on itself: the save checks its new membership
            // against the copy, which covers an expulsion in flight.
            match save_and_publish(self.projects, self.events, &project, update, None).await? {
                SaveMembersOutcome::Saved => {
                    return Ok(OpenedProject {
                        project,
                        role: Role::Member,
                    });
                }
                SaveMembersOutcome::NotInOrganization => {
                    return Err(JoinProjectWithCodeError::NotAllowed);
                }
                // The members, the code or the admission changed in the
                // meantime: read everything again and decide again.
                SaveMembersOutcome::Stale => {}
                // Joining revokes nothing, removes no admin and has no
                // authority of its own.
                SaveMembersOutcome::StillValid
                | SaveMembersOutcome::AuthorityLost
                | SaveMembersOutcome::LastAdmin => {
                    return Err(JoinProjectWithCodeError::Changed);
                }
            }
        }
        Err(JoinProjectWithCodeError::Changed)
    }
}
