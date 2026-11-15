use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, OrganizationAccess, ProjectRepository, SaveMembersOutcome, StorageError,
};
use super::standing::{admin_standings, refresh_standing};
use crate::domain::{
    AccountId, MembersUpdate, MembersViolation, Membership, MembershipChange, OrganizationId,
    OrganizationStanding, Project, ProjectAction, ProjectId, Role,
};

/// Why an actor may not act on the members of a project.
enum Refusal {
    NotAllowed,
    NotFound,
}

/// The project `actor` manages the members of, with the membership it is
/// authorized with, if it may (D24, D25): it
/// may work in the organization, as the identity module says now; its
/// membership of the project counts (otherwise «not found», so nobody
/// learns which projects exist); and its role allows managing members.
async fn project_managed_by<P, O>(
    projects: &P,
    organizations: &O,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
) -> Result<Result<(Project, Membership), Refusal>, StorageError>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    let standing = organizations.standing(actor, organization).await?;
    if !standing.may_work() {
        return Ok(Err(Refusal::NotAllowed));
    }
    let Some(found) = projects.find_by_id(project).await? else {
        return Ok(Err(Refusal::NotFound));
    };
    if found.organization_id() != organization {
        return Ok(Err(Refusal::NotFound));
    }
    // A membership granted before the actor's current admission no longer
    // counts, even before it is removed (D25).
    let Some(membership) = projects
        .find_membership(project, actor)
        .await?
        .filter(|membership| membership.is_valid_under(&standing))
    else {
        return Ok(Err(Refusal::NotFound));
    };
    if !membership.role().allows(ProjectAction::ManageMembers) {
        return Ok(Err(Refusal::NotAllowed));
    }
    Ok(Ok((found, membership)))
}

/// Saves the update and publishes its events once stored. `authority` is
/// the membership the actor was authorized with, which the storage checks
/// again in the same atomic save (D25); a reaction has none.
async fn save_and_publish<P, E>(
    projects: &P,
    events: &E,
    project: &Project,
    update: MembersUpdate,
    authority: Option<&Membership>,
) -> Result<SaveMembersOutcome, StorageError>
where
    P: ProjectRepository,
    E: EventPublisher,
{
    let outcome = projects
        .save_members(project, &update.changes, &update.events, authority)
        .await?;
    if outcome == SaveMembersOutcome::Saved {
        for event in update.events {
            // Best effort: the event is already stored.
            let _ = events.publish(event).await;
        }
    }
    Ok(outcome)
}

/// Use case: reaction to the identity module telling that someone joined an
/// organization, or founded it (D25). It refreshes this module's copy of
/// whether the account may work in the organization, which every change of
/// the members of a project checks atomically. The composition root calls
/// it when the event arrives; an expulsion or a readmission goes to
/// [`RemoveFromOrganizationProjects`], which refreshes it too. It can arrive late, twice or out of order: the copy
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
        let (mut project, authority) = project_managed_by(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
        )
        .await??;
        // The freshest answer of the identity module, kept in this module's
        // copy; the save checks the copy atomically (D25).
        let standing =
            refresh_standing(self.projects, self.organizations, account, organization).await?;
        let members = self.projects.find_memberships(project.id()).await?;
        let update = project
            .add_member(
                &members,
                &standing,
                role,
                actor,
                self.ids.generate(),
                self.clock.now(),
            )
            .map_err(|violation| match violation {
                MembersViolation::AlreadyMember => AddProjectMemberError::AlreadyMember,
                MembersViolation::NotInOrganization => AddProjectMemberError::NotInOrganization,
                // Adding someone neither needs a member, nor removes an admin,
                // nor revokes anything.
                MembersViolation::NotMember
                | MembersViolation::LastAdmin
                | MembersViolation::StillValid
                | MembersViolation::SameRole => AddProjectMemberError::Changed,
            })?;
        let added = update
            .changes
            .iter()
            .find_map(|change| match change {
                MembershipChange::Added(membership) => Some(membership.clone()),
                _ => None,
            })
            .ok_or(AddProjectMemberError::Changed)?;
        match save_and_publish(
            self.projects,
            self.events,
            &project,
            update,
            Some(&authority),
        )
        .await?
        {
            SaveMembersOutcome::Saved => Ok(added),
            // Expelled, or readmitted, while the change was in flight.
            SaveMembersOutcome::AuthorityLost => Err(AddProjectMemberError::NotAllowed),
            // Replacing an old admin membership while the only admin who
            // counts lost it: the members changed.
            SaveMembersOutcome::LastAdmin => Err(AddProjectMemberError::Changed),
            SaveMembersOutcome::NotInOrganization => Err(AddProjectMemberError::NotInOrganization),
            // Adding someone revokes nothing, so the members or the
            // admission changed.
            SaveMembersOutcome::Stale | SaveMembersOutcome::StillValid => {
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
        let (mut project, authority) = project_managed_by(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
        )
        .await??;
        let members = self.projects.find_memberships(project.id()).await?;
        let standings =
            admin_standings(self.projects, self.organizations, &members, organization).await?;
        let update = project
            .remove_member(
                &members,
                &standings,
                account,
                actor,
                self.ids.generate(),
                self.clock.now(),
            )
            .map_err(|violation| match violation {
                MembersViolation::NotMember => RemoveProjectMemberError::NotMember,
                MembersViolation::LastAdmin => RemoveProjectMemberError::LastAdmin,
                // Removing someone neither adds, revokes nor gives a role to
                // anybody.
                MembersViolation::AlreadyMember
                | MembersViolation::NotInOrganization
                | MembersViolation::StillValid
                | MembersViolation::SameRole => RemoveProjectMemberError::Changed,
            })?;
        match save_and_publish(
            self.projects,
            self.events,
            &project,
            update,
            Some(&authority),
        )
        .await?
        {
            SaveMembersOutcome::Saved => Ok(()),
            // Expelled, or readmitted, while the change was in flight.
            SaveMembersOutcome::AuthorityLost => Err(RemoveProjectMemberError::NotAllowed),
            // Another admin stopped counting after the decision.
            SaveMembersOutcome::LastAdmin => Err(RemoveProjectMemberError::LastAdmin),
            // Removing someone adds and expels nobody, so only the members
            // changed.
            SaveMembersOutcome::Stale
            | SaveMembersOutcome::NotInOrganization
            | SaveMembersOutcome::StillValid => Err(RemoveProjectMemberError::Changed),
        }
    }
}

/// Why the role of a member of the project did not change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeProjectMemberRoleError {
    /// The actor may not work in the organization's projects, or it is not
    /// an admin of the project.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
    NotFound,
    /// The account is not a member of the project, or its membership no
    /// longer counts: it was expelled from the organization, or readmitted
    /// since it was granted, and has to be added again (D25).
    NotMember,
    /// The member already has that role: nothing changed.
    SameRole,
    /// It is the only admin of the project that counts, which always keeps
    /// one.
    LastAdmin,
    /// The members of the project changed in the meantime; nothing was
    /// saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ChangeProjectMemberRoleError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for ChangeProjectMemberRoleError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
        }
    }
}

/// Use case: an admin of the project gives a member another role (E3-2),
/// maybe themselves, but never takes the admin role from the last admin
/// that counts. The membership keeps the admission it was granted in.
pub struct ChangeProjectMemberRole<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> ChangeProjectMemberRole<'a, P, O, E, C, G>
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

    /// `actor` gives `account` `role` in `project` of `organization`, and
    /// gets the membership as saved.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        account: AccountId,
        role: Role,
    ) -> Result<Membership, ChangeProjectMemberRoleError> {
        let (mut project, authority) = project_managed_by(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
        )
        .await??;
        let members = self.projects.find_memberships(project.id()).await?;
        let standings =
            admin_standings(self.projects, self.organizations, &members, organization).await?;
        // The freshest answer of the identity module, kept in this module's
        // copy; the save checks the copy atomically (D25).
        let standing =
            refresh_standing(self.projects, self.organizations, account, organization).await?;
        let update = project
            .change_member_role(
                &members,
                &standings,
                &standing,
                role,
                actor,
                self.ids.generate(),
                self.clock.now(),
            )
            .map_err(|violation| match violation {
                MembersViolation::NotMember => ChangeProjectMemberRoleError::NotMember,
                MembersViolation::SameRole => ChangeProjectMemberRoleError::SameRole,
                MembersViolation::LastAdmin => ChangeProjectMemberRoleError::LastAdmin,
                // Changing a role neither adds, nor checks the organization,
                // nor revokes anybody.
                MembersViolation::AlreadyMember
                | MembersViolation::NotInOrganization
                | MembersViolation::StillValid => ChangeProjectMemberRoleError::Changed,
            })?;
        let changed = update
            .changes
            .iter()
            .find_map(|change| match change {
                MembershipChange::RoleChanged(membership) => Some(membership.clone()),
                _ => None,
            })
            .ok_or(ChangeProjectMemberRoleError::Changed)?;
        match save_and_publish(
            self.projects,
            self.events,
            &project,
            update,
            Some(&authority),
        )
        .await?
        {
            SaveMembersOutcome::Saved => Ok(changed),
            // Expelled, or readmitted, while the change was in flight.
            SaveMembersOutcome::AuthorityLost => Err(ChangeProjectMemberRoleError::NotAllowed),
            // Another admin stopped counting after the decision.
            SaveMembersOutcome::LastAdmin => Err(ChangeProjectMemberRoleError::LastAdmin),
            // The members changed, or the member stopped counting after the
            // decision (reading again gives «not a member»). Changing a role
            // adds and revokes nobody.
            SaveMembersOutcome::Stale
            | SaveMembersOutcome::NotInOrganization
            | SaveMembersOutcome::StillValid => Err(ChangeProjectMemberRoleError::Changed),
        }
    }
}

/// Why someone expelled or readmitted has not left yet every project where
/// its membership no longer counts. The reaction can be repeated: what it
/// already did is not done again.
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

/// Use case: reaction to `MemberExpelled` and to `MemberReadmitted` of the
/// identity module (D25). It removes the account from every project of the
/// organization where its membership no longer counts: granted before it
/// was expelled, or before it was readmitted. If it was the only admin of
/// one, the Owner of the organization becomes its admin. The composition
/// root calls it when either event arrives; it has no actor of its own, and
/// its events carry as actor who expelled or readmitted.
///
/// First it refreshes this module's copy of whether the account may work
/// in the organization. A membership that no longer counts stops counting
/// at once, everywhere, even before this removes it. Each removal is saved
/// only while the copy still says that membership does not count, so a
/// membership granted after a readmission is never removed, however late,
/// often or out of order this arrives.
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

    /// `actor` expelled `account` from `organization`, or readmitted it.
    pub async fn execute(
        &self,
        account: AccountId,
        organization: OrganizationId,
        actor: AccountId,
    ) -> Result<(), RemoveFromOrganizationProjectsError> {
        refresh_standing(self.projects, self.organizations, account, organization).await?;
        let owner = self
            .organizations
            .owner_of(organization)
            .await?
            .ok_or(RemoveFromOrganizationProjectsError::NoOwner)?;
        // The Owner may take over a project: make sure the copy knows it.
        let owner =
            refresh_standing(self.projects, self.organizations, owner, organization).await?;
        let projects = self
            .projects
            .find_projects_of_member(organization, account)
            .await?;
        for (project, _) in projects {
            self.revoke(project.id(), organization, account, &owner, actor)
                .await?;
        }
        Ok(())
    }

    /// Removes `account` from one project if its membership there no longer
    /// counts, reading it again while its members change in the meantime.
    async fn revoke(
        &self,
        project: ProjectId,
        organization: OrganizationId,
        account: AccountId,
        owner: &OrganizationStanding,
        actor: AccountId,
    ) -> Result<(), RemoveFromOrganizationProjectsError> {
        for _ in 0..Self::ATTEMPTS {
            let Some(mut current) = self.projects.find_by_id(project).await? else {
                return Ok(());
            };
            let members = self.projects.find_memberships(project).await?;
            // The copy as it is now: the storage checks it again when saving.
            let standing = self
                .projects
                .find_standing(organization, account)
                .await?
                .unwrap_or_else(|| OrganizationStanding::outsider(organization, account));
            let standings =
                admin_standings(self.projects, self.organizations, &members, organization).await?;
            let update = match current.revoke_member(
                &members,
                &standings,
                &standing,
                owner,
                actor,
                self.ids.generate(),
                self.ids.generate(),
                self.clock.now(),
            ) {
                Ok(update) => update,
                // Already gone (an earlier delivery, or an admin, removed it),
                // or granted within its current admission: nothing to do.
                Err(MembersViolation::NotMember | MembersViolation::StillValid) => {
                    return Ok(());
                }
                // The Owner cannot be expelled; nothing sensible to do. A
                // revocation adds nobody, and only gives the Owner the admin
                // role when it is not one already.
                Err(
                    MembersViolation::LastAdmin
                    | MembersViolation::AlreadyMember
                    | MembersViolation::NotInOrganization
                    | MembersViolation::SameRole,
                ) => {
                    return Err(RemoveFromOrganizationProjectsError::NoOwner);
                }
            };
            // A reaction has no actor of its own to authorize.
            match save_and_publish(self.projects, self.events, &current, update, None).await? {
                SaveMembersOutcome::Saved => return Ok(()),
                // The members or the copy changed in the meantime: read again.
                SaveMembersOutcome::Stale
                | SaveMembersOutcome::StillValid
                | SaveMembersOutcome::AuthorityLost
                | SaveMembersOutcome::LastAdmin => {}
                // Only the Owner is ever added here, and the copy knows it.
                SaveMembersOutcome::NotInOrganization => {
                    return Err(RemoveFromOrganizationProjectsError::NoOwner);
                }
            }
        }
        Err(RemoveFromOrganizationProjectsError::Changed)
    }
}
