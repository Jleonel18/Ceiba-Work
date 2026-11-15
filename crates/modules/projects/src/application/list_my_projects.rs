use super::authorization::may_view;
use super::ports::{OrganizationAccess, ProjectRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, ProjectId, ProjectKey, ProjectName, Role};

/// One of the actor's projects, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub key: ProjectKey,
    pub name: ProjectName,
    /// The actor's role in the project.
    pub role: Role,
}

/// Why the projects were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListMyProjectsError {
    /// The actor may not work in the organization's projects: it is not an
    /// active member of it, or it was expelled.
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ListMyProjectsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a person sees the projects of an organization they are a
/// member of, to switch from one to another (E2-2).
pub struct ListMyProjects<'a, P, O> {
    projects: &'a P,
    organizations: &'a O,
}

impl<'a, P, O> ListMyProjects<'a, P, O>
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

    /// The projects of `organization` that `actor` is a member of, sorted
    /// by key.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<Vec<ProjectSummary>, ListMyProjectsError> {
        let standing = self.organizations.standing(actor, organization).await?;
        if !standing.may_work() {
            return Err(ListMyProjectsError::NotAllowed);
        }
        let mut summaries: Vec<ProjectSummary> = self
            .projects
            .find_projects_of_member(organization, actor)
            .await?
            .into_iter()
            // A membership granted before its current admission no longer
            // counts, even before it is removed (D25); nor one whose role
            // may not view the project (D26).
            .filter(|(_, membership)| may_view(membership, &standing))
            .map(|(project, membership)| ProjectSummary {
                id: project.id(),
                key: project.key().clone(),
                name: project.name().clone(),
                role: membership.role(),
            })
            .collect();
        // Sorted here, not in the storage, so both engines agree.
        summaries.sort_by(|one, other| one.key.as_str().cmp(other.key.as_str()));
        Ok(summaries)
    }
}
