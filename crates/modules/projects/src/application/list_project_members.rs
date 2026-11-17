use super::authorization::{Refusal, authorize};
use super::ports::{OrganizationAccess, ProjectRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, ProjectAction, ProjectId, Role};

/// A member of a project, as the list of members shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectMember {
    pub account_id: AccountId,
    pub role: Role,
}

/// Why the members were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListProjectMembersError {
    /// The actor may not work in the organization's projects.
    NotAllowed,
    /// No project of the organization has that identifier, or the actor is
    /// not a member of it: the same answer, so nobody learns which projects
    /// exist.
    NotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListProjectMembersError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member of a project sees who else belongs to it and with
/// which role (E3-1).
pub struct ListProjectMembers<'a, P, O> {
    projects: &'a P,
    organizations: &'a O,
}

impl<'a, P, O> ListProjectMembers<'a, P, O>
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

    /// The members of `project` whose membership counts, by account
    /// identifier, if `actor` is a member of it. Each one counts under what
    /// the identity module says now about its account (D25), so a
    /// membership that the cleanup has not removed yet is left out.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Vec<ProjectMember>, ListProjectMembersError> {
        authorize(
            self.projects,
            self.organizations,
            actor,
            organization,
            project,
            ProjectAction::ViewProject,
        )
        .await?
        .map_err(|refusal| match refusal {
            Refusal::NotAllowed => ListProjectMembersError::NotAllowed,
            Refusal::NotFound => ListProjectMembersError::NotFound,
        })?;
        let mut listed = Vec::new();
        for membership in self.projects.find_memberships(project).await? {
            let standing = self
                .organizations
                .standing(membership.account_id(), organization)
                .await?;
            if membership.is_valid_under(&standing) {
                listed.push(ProjectMember {
                    account_id: membership.account_id(),
                    role: membership.role(),
                });
            }
        }
        listed.sort_by_key(|member| member.account_id);
        Ok(listed)
    }
}
