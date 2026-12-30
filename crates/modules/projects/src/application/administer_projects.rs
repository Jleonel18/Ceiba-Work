//! Whoever administers the organization manages any of its projects (E3-4,
//! D104).

use std::collections::HashMap;

use ceiba_kernel::{Clock, IdGenerator};

use super::manage_members::save_and_publish;
use super::open_project::OpenedProject;
use super::ports::{
    EventPublisher, OrganizationAccess, ProjectRepository, SaveMembersOutcome, StorageError,
};
use super::standing::refresh_standing;
use crate::domain::{
    AccountId, MembersViolation, OrganizationId, OrganizationStanding, ProjectId, ProjectKey,
    ProjectName, Role,
};

/// A project of the organization, as whoever administers it sees it without
/// being a member: enough to know which one needs an admin, and nothing of
/// what is inside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationProject {
    pub id: ProjectId,
    pub key: ProjectKey,
    pub name: ProjectName,
    /// How many members have a membership that counts.
    pub members: usize,
    /// Its admins who can act now, by account identifier. With none, nobody
    /// can manage the project.
    pub admins: Vec<AccountId>,
    /// The role of whoever asks, if they are a member of it.
    pub role: Option<Role>,
}

/// Why the projects of the organization were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListOrganizationProjectsError {
    /// The actor does not administer the organization.
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ListOrganizationProjectsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: the Owner or an admin of an organization sees all its projects
/// (E3-4), also those they are not a member of.
pub struct ListOrganizationProjects<'a, P, O> {
    projects: &'a P,
    organizations: &'a O,
}

impl<'a, P, O> ListOrganizationProjects<'a, P, O>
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

    /// The projects of `organization`: first those without an admin who can
    /// act, and each group by key. Whether a membership counts is what the
    /// identity module says now about its account (D25).
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<Vec<OrganizationProject>, ListOrganizationProjectsError> {
        if !self
            .organizations
            .may_administer_projects(actor, organization)
            .await?
        {
            return Err(ListOrganizationProjectsError::NotAllowed);
        }
        // Asked once per account, however many projects it is in.
        let mut standings: HashMap<AccountId, OrganizationStanding> = HashMap::new();
        let mut listed = Vec::new();
        for (project, memberships) in self
            .projects
            .find_projects_of_organization(organization)
            .await?
        {
            let mut members = 0;
            let mut admins = Vec::new();
            let mut role = None;
            for membership in memberships {
                let account = membership.account_id();
                let standing = match standings.get(&account) {
                    Some(standing) => standing.clone(),
                    None => {
                        let standing = self.organizations.standing(account, organization).await?;
                        standings.insert(account, standing.clone());
                        standing
                    }
                };
                if !membership.is_valid_under(&standing) {
                    continue;
                }
                members += 1;
                if membership.role() == Role::Admin {
                    admins.push(account);
                }
                if account == actor {
                    role = Some(membership.role());
                }
            }
            admins.sort();
            listed.push(OrganizationProject {
                id: project.id(),
                key: project.key().clone(),
                name: project.name().clone(),
                members,
                admins,
                role,
            });
        }
        // Sorted here, not in the storage, so both engines agree.
        listed.sort_by(|one, other| {
            (!one.admins.is_empty(), one.key.as_str())
                .cmp(&(!other.admins.is_empty(), other.key.as_str()))
        });
        Ok(listed)
    }
}

/// Why the actor did not become an admin of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BecomeProjectAdminError {
    /// The actor does not administer the organization, or was expelled from
    /// it in the meantime.
    NotAllowed,
    /// No project of the organization has that identifier.
    NotFound,
    /// The actor is already an admin of the project.
    AlreadyAdmin,
    /// The members of the project kept changing in the meantime, even after
    /// reading them again; nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for BecomeProjectAdminError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: the Owner or an admin of an organization becomes an admin of
/// one of its projects (E3-4, D104). From then on they are one more admin of
/// it, whom the rest see, with an ordinary membership: every other use case
/// authorizes them as always, and they keep it if they stop administering
/// the organization.
///
/// That the actor administers the organization is asked before saving, not
/// in the same operation: someone who loses the role in between may still
/// get in. An expulsion this module already knows about is refused by the
/// save, and one it does not know about yet leaves a membership that counts
/// for nothing (D25).
pub struct BecomeProjectAdmin<'a, P, O, E, C, G> {
    projects: &'a P,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, P, O, E, C, G> BecomeProjectAdmin<'a, P, O, E, C, G>
where
    P: ProjectRepository,
    O: OrganizationAccess,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    /// How many times the project is read again when its members changed in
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

    /// `actor` becomes an admin of `project`, of `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<OpenedProject, BecomeProjectAdminError> {
        for _ in 0..Self::ATTEMPTS {
            if !self
                .organizations
                .may_administer_projects(actor, organization)
                .await?
            {
                return Err(BecomeProjectAdminError::NotAllowed);
            }
            let standing =
                refresh_standing(self.projects, self.organizations, actor, organization).await?;
            let Some(mut found) = self
                .projects
                .find_by_id(project)
                .await?
                .filter(|project| project.organization_id() == organization)
            else {
                return Err(BecomeProjectAdminError::NotFound);
            };
            let members = self.projects.find_memberships(project).await?;
            let update = found
                .become_admin(
                    &members,
                    &standing,
                    || self.ids.generate(),
                    self.clock.now(),
                )
                .map_err(|violation| match violation {
                    MembersViolation::NotInOrganization => BecomeProjectAdminError::NotAllowed,
                    MembersViolation::SameRole => BecomeProjectAdminError::AlreadyAdmin,
                    // Becoming an admin takes nobody out and uses no code.
                    MembersViolation::AlreadyMember
                    | MembersViolation::NotMember
                    | MembersViolation::LastAdmin
                    | MembersViolation::StillValid
                    | MembersViolation::RemovedByAdmin => BecomeProjectAdminError::Changed,
                })?;
            // The actor acts on itself, as when joining with the code: the
            // save checks its own membership against the copy.
            match save_and_publish(self.projects, self.events, &found, update, None).await? {
                SaveMembersOutcome::Saved => {
                    return Ok(OpenedProject {
                        project: found,
                        role: Role::Admin,
                    });
                }
                SaveMembersOutcome::NotInOrganization => {
                    return Err(BecomeProjectAdminError::NotAllowed);
                }
                // The members or the admission changed: read and decide again.
                SaveMembersOutcome::Stale => {}
                SaveMembersOutcome::StillValid
                | SaveMembersOutcome::AuthorityLost
                | SaveMembersOutcome::LastAdmin => {
                    return Err(BecomeProjectAdminError::Changed);
                }
            }
        }
        Err(BecomeProjectAdminError::Changed)
    }
}
