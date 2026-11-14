use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, OrganizationAccess, ProjectRepository, SaveMembersOutcome, StorageError,
};
use crate::domain::{
    AccountId, MembersUpdate, MembersViolation, Membership, OrganizationId, OrganizationStanding,
    Project, ProjectAction, ProjectId, Role,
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

/// Saves the update and publishes its events once stored.
async fn save_and_publish<P, E>(
    projects: &P,
    events: &E,
    project: &Project,
    update: MembersUpdate,
) -> Result<SaveMembersOutcome, StorageError>
where
    P: ProjectRepository,
    E: EventPublisher,
{
    let outcome = projects
        .save_members(project, &update.changes, &update.events)
        .await?;
    if outcome == SaveMembersOutcome::Saved {
        for event in update.events {
            // Best effort: the event is already stored.
            let _ = events.publish(event).await;
        }
    }
    Ok(outcome)
}

/// Refreshes this module's copy of whether `account` may work in
/// `organization` with what the identity module stores now (D25), and
/// returns the copy as it is stored afterwards: the newer of the two.
async fn refresh_standing<P, O>(
    projects: &P,
    organizations: &O,
    account: AccountId,
    organization: OrganizationId,
) -> Result<OrganizationStanding, StorageError>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    let current = organizations.standing(account, organization).await?;
    projects.save_standing(&current).await?;
    Ok(projects
        .find_standing(organization, account)
        .await?
        .unwrap_or(current))
}

/// Use case: reaction to the identity module telling that a membership of
/// an organization changed: an organization founded, someone joined or was
/// readmitted (D25). It refreshes this module's copy of whether the account
/// may work in the organization, which every change of the members of a
/// project checks atomically. The composition root calls it when the event
/// arrives; an expulsion goes to [`RemoveFromOrganizationProjects`], which
/// refreshes it too. It can arrive late, twice or out of order: the copy
/// keeps the newest answer.
pub struct RefreshOrganizationStanding<'a, P, O> {
    projects: &'a P,
    organizations: &'a O,
}

impl<'a, P, O> RefreshOrganizationStanding<'a, P, O>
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

    /// The membership of `account` in `organization` changed.
    pub async fn execute(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<(), StorageError> {
        refresh_standing(self.projects, self.organizations, account, organization).await?;
        Ok(())
    }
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
        // The freshest answer of the identity module, kept in this module's
        // copy; the save checks the copy atomically (D25).
        refresh_standing(self.projects, self.organizations, account, organization).await?;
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
        match save_and_publish(self.projects, self.events, &project, update).await? {
            SaveMembersOutcome::Saved => Ok(added),
            SaveMembersOutcome::NotInOrganization => Err(AddProjectMemberError::NotInOrganization),
            // Adding someone expels nobody, so only the members changed.
            SaveMembersOutcome::Stale | SaveMembersOutcome::StillInOrganization => {
                Err(AddProjectMemberError::Changed)
            }
        }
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
        match save_and_publish(self.projects, self.events, &project, update).await? {
            SaveMembersOutcome::Saved => Ok(()),
            // Removing someone adds and expels nobody, so only the members
            // changed.
            SaveMembersOutcome::Stale
            | SaveMembersOutcome::NotInOrganization
            | SaveMembersOutcome::StillInOrganization => Err(RemoveProjectMemberError::Changed),
        }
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
/// First it refreshes this module's copy of whether the account may work
/// in the organization, and from then on no addition of it is saved. Then
/// it removes it from each project, and each removal is saved only while
/// the copy still says it is expelled. So an addition saved before the
/// copy changed is found and removed, and a reaction that arrives late,
/// twice or after a readmission removes nothing it should not.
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
        let standing =
            refresh_standing(self.projects, self.organizations, account, organization).await?;
        if standing.may_work() {
            // Readmitted before the reaction arrived: it keeps its projects.
            return Ok(());
        }
        let owner = self
            .organizations
            .owner_of(organization)
            .await?
            .ok_or(RemoveFromOrganizationProjectsError::NoOwner)?;
        // The Owner may take over a project: make sure the copy knows it.
        refresh_standing(self.projects, self.organizations, owner, organization).await?;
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
            match save_and_publish(self.projects, self.events, &current, update).await? {
                SaveMembersOutcome::Saved => return Ok(()),
                // The members changed in the meantime: read them again.
                SaveMembersOutcome::Stale => {}
                // Readmitted in the meantime: it keeps this project.
                SaveMembersOutcome::StillInOrganization => return Ok(()),
                // Only the Owner is ever added here, and the copy knows it.
                SaveMembersOutcome::NotInOrganization => {
                    return Err(RemoveFromOrganizationProjectsError::NoOwner);
                }
            }
        }
        Err(RemoveFromOrganizationProjectsError::Changed)
    }
}
