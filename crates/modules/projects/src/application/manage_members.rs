use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, OrganizationAccess, ProjectRepository, SaveMembersOutcome, StorageError,
};
use crate::domain::{
    AccountId, MembersUpdate, MembersViolation, Membership, OrganizationId, Project, ProjectAction,
    ProjectId, Role,
};

/// Why an actor may not act on the members of a project.
enum Refusal {
    NotAllowed,
    NotFound,
}

/// The project `actor` manages the members of, if it may (D24, D25): it
/// may work in the organization's projects, it is a member of the project
/// (otherwise «not found», so nobody learns which projects exist) and its
/// role allows managing members.
async fn project_managed_by<P, O>(
    projects: &P,
    organizations: &O,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
) -> Result<Result<Project, Refusal>, StorageError>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    if !organizations.may_use_projects(actor, organization).await? {
        return Ok(Err(Refusal::NotAllowed));
    }
    let Some(found) = projects.find_by_id(project).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    if found.organization_id() != organization {
        return Ok(Err(Refusal::NotFound));
    }
    let Some(membership) = projects.find_membership(project, actor).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    if !membership.role().allows(ProjectAction::ManageMembers) {
        return Ok(Err(Refusal::NotAllowed));
    }
    Ok(Ok(found))
}

/// Saves the update and publishes its events. `Ok(false)` when the members
/// changed in the meantime and nothing was saved.
async fn save_and_publish<P, E>(
    projects: &P,
    events: &E,
    project: &Project,
    update: MembersUpdate,
) -> Result<bool, StorageError>
where
    P: ProjectRepository,
    E: EventPublisher,
{
    let outcome = projects
        .save_members(project, &update.changes, &update.events)
        .await?;
    if outcome == SaveMembersOutcome::Stale {
        return Ok(false);
    }
    for event in update.events {
        // Best effort: the event is already stored.
        let _ = events.publish(event).await;
    }
    Ok(true)
}

/// Why nobody was added to the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddProjectMemberError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
    NotFound,
    /// The account may not work in the organization: it does not belong to
    /// it, it was expelled or it is deactivated.
    NotInOrganization,
    AlreadyMember,
    /// The members of the project changed in the meantime; nothing was
    /// saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for AddProjectMemberError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for AddProjectMemberError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
    }
}

/// Use case: an admin of the project adds someone of the organization to
/// it, with a role (E3-1).
pub struct AddProjectMember<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> AddProjectMember<'a, P, O, E, C, G>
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

    /// `actor` adds `account` to `project` of `organization` with `role`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        account: AccountId,
        role: Role,
    ) -> Result<Membership, AddProjectMemberError> {
        let mut project = project_managed_by(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
        )
        .await??;
        if !self
            .organizations
            .may_use_projects(account, organization)
            .await?
        {
            return Err(AddProjectMemberError::NotInOrganization);
        }
        let members = self.projects.find_memberships(project.id()).await?;
        let update = project
            .add_member(
                &members,
                account,
                role,
                actor,
                self.ids.generate(),
                self.clock.now(),
            )
            .map_err(|violation| match violation {
                MembersViolation::AlreadyMember => AddProjectMemberError::AlreadyMember,
                // Adding someone neither needs a member nor removes an admin.
                MembersViolation::NotMember | MembersViolation::LastAdmin => {
                    AddProjectMemberError::Changed
                }
            })?;
        let added = update.changes[0].membership().clone();
        if !save_and_publish(self.projects, self.events, &project, update).await? {
            return Err(AddProjectMemberError::Changed);
        }
        Ok(added)
    }
}

/// Why nobody was removed from the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveProjectMemberError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
    NotFound,
    /// The account is not a member of the project.
    NotMember,
    /// It is the only admin of the project, which always keeps one.
    LastAdmin,
    /// The members of the project changed in the meantime; nothing was
    /// saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for RemoveProjectMemberError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for RemoveProjectMemberError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
    }
}

/// Use case: an admin of the project removes someone from it, maybe
/// themselves, but never the last admin (E3-1). The membership is deleted;
/// the events keep the history (D25).
pub struct RemoveProjectMember<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> RemoveProjectMember<'a, P, O, E, C, G>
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

    /// `actor` removes `account` from `project` of `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        account: AccountId,
    ) -> Result<(), RemoveProjectMemberError> {
        let mut project = project_managed_by(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
        )
        .await??;
        let members = self.projects.find_memberships(project.id()).await?;
        let update = project
            .remove_member(
                &members,
                account,
                actor,
                self.ids.generate(),
                self.clock.now(),
            )
            .map_err(|violation| match violation {
                MembersViolation::NotMember => RemoveProjectMemberError::NotMember,
                MembersViolation::LastAdmin => RemoveProjectMemberError::LastAdmin,
                // Removing someone never adds anybody.
                MembersViolation::AlreadyMember => RemoveProjectMemberError::Changed,
            })?;
        if !save_and_publish(self.projects, self.events, &project, update).await? {
            return Err(RemoveProjectMemberError::Changed);
        }
        Ok(())
    }
}

/// Why someone expelled from an organization has not left all of its
/// projects yet. The reaction can be repeated: what it already did is not
/// done again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveFromOrganizationProjectsError {
    /// The members of a project kept changing in the meantime; try again.
    Changed,
    /// The organization has no Owner to take over a project left without
    /// admin: it does not exist.
    NoOwner,
    Storage(StorageError),
}

impl From<StorageError> for RemoveFromOrganizationProjectsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: reaction to `MemberExpelled` of the identity module (D25).
/// Whoever was expelled from an organization leaves all of its projects in
/// it; if it was the only admin of one, the Owner of the organization
/// becomes its admin. The composition root calls it when the event
/// arrives; it has no actor of its own, and its events carry as actor who
/// expelled.
///
/// It may arrive more than once, or late: it only removes someone who
/// still may not work in the organization, so a delivery after a
/// readmission changes nothing.
pub struct RemoveFromOrganizationProjects<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> RemoveFromOrganizationProjects<'a, P, O, E, C, G>
where
    P: ProjectRepository,
    O: OrganizationAccess,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    /// How many times a project is read again when its members changed in
    /// the meantime, before giving up.
    const ATTEMPTS: usize = 3;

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

    /// `expelled_by` expelled `account` from `organization`.
    pub async fn execute(
        &self,
        account: AccountId,
        organization: OrganizationId,
        expelled_by: AccountId,
    ) -> Result<(), RemoveFromOrganizationProjectsError> {
        if self
            .organizations
            .may_use_projects(account, organization)
            .await?
        {
            // Readmitted before the reaction arrived: it keeps its projects.
            return Ok(());
        }
        let owner = self
            .organizations
            .owner_of(organization)
            .await?
            .ok_or(RemoveFromOrganizationProjectsError::NoOwner)?;
        let projects = self
            .projects
            .find_projects_of_member(organization, account)
            .await?;
        for (project, _) in projects {
            self.leave(project.id(), account, owner, expelled_by)
                .await?;
        }
        Ok(())
    }

    /// Removes `account` from one project, reading it again while its
    /// members change in the meantime.
    async fn leave(
        &self,
        project: ProjectId,
        account: AccountId,
        owner: AccountId,
        expelled_by: AccountId,
    ) -> Result<(), RemoveFromOrganizationProjectsError> {
        for _ in 0..Self::ATTEMPTS {
            let Some(mut current) = self.projects.find_by_id(project).await? else {
                return Ok(());
            };
            let members = self.projects.find_memberships(project).await?;
            let update = match current.remove_expelled_member(
                &members,
                account,
                owner,
                expelled_by,
                self.ids.generate(),
                self.ids.generate(),
                self.clock.now(),
            ) {
                Ok(update) => update,
                // Already gone: an earlier delivery, or an admin, removed it.
                Err(MembersViolation::NotMember) => return Ok(()),
                // The Owner cannot be expelled; nothing sensible to do.
                Err(MembersViolation::LastAdmin | MembersViolation::AlreadyMember) => {
                    return Err(RemoveFromOrganizationProjectsError::NoOwner);
                }
            };
            if save_and_publish(self.projects, self.events, &current, update).await? {
                return Ok(());
            }
        }
        Err(RemoveFromOrganizationProjectsError::Changed)
    }
}
