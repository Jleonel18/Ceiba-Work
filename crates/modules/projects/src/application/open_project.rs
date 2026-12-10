use super::authorization::may_view;
use super::ports::{OrganizationAccess, ProjectRepository, StorageError};
use crate::domain::{
    AccountId, OrganizationId, OrganizationStanding, Project, ProjectId, ProjectKey, Role,
};

/// A project the actor switched to, with the actor's role in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedProject {
    pub project: Project,
    pub role: Role,
}

/// Why the project was not opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenProjectError {
    /// The actor may not work in the organization's projects: it is not an
    /// active member of it, or it was expelled.
    NotAllowed,
    /// No project of the organization has that key, or the actor is not a
    /// member of it: the same answer, so nobody learns which keys exist.
    NotFound,
    Storage(StorageError),
}

impl From<StorageError> for OpenProjectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a person switches to another of their projects by its key
/// (E2-2), as written in an address or picked from the list.
pub struct OpenProject<'a, P, O> {
    projects: &'a P,
    organizations: &'a O,
}

impl<'a, P, O> OpenProject<'a, P, O>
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

    /// The project of `organization` with `key` (any case, as in
    /// `ProjectKey`), if `actor` is a member of it.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        key: &str,
    ) -> Result<OpenedProject, OpenProjectError> {
        let standing = self.organizations.standing(actor, organization).await?;
        if !standing.may_work() {
            return Err(OpenProjectError::NotAllowed);
        }
        let key = ProjectKey::new(key).map_err(|_| OpenProjectError::NotFound)?;
        let project = self
            .projects
            .find_by_key(organization, &key)
            .await?
            .ok_or(OpenProjectError::NotFound)?;
        self.opened(actor, &standing, project).await
    }

    /// The project of `organization` with this identifier, if `actor` is a
    /// member of it. For the callers that hold the identifier, which stays
    /// valid when the key changes (E2-4, D30). A project of another
    /// organization is not found, as one that does not exist.
    pub async fn execute_by_id(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<OpenedProject, OpenProjectError> {
        let standing = self.organizations.standing(actor, organization).await?;
        if !standing.may_work() {
            return Err(OpenProjectError::NotAllowed);
        }
        let project = self
            .projects
            .find_by_id(project)
            .await?
            .filter(|project| project.organization_id() == organization)
            .ok_or(OpenProjectError::NotFound)?;
        self.opened(actor, &standing, project).await
    }

    /// The same answer for a project the actor is not a member of, or whose
    /// membership no longer counts, whichever way it was found.
    async fn opened(
        &self,
        actor: AccountId,
        standing: &OrganizationStanding,
        project: Project,
    ) -> Result<OpenedProject, OpenProjectError> {
        let membership = self
            .projects
            .find_membership(project.id(), actor)
            .await?
            .filter(|membership| may_view(membership, standing))
            .ok_or(OpenProjectError::NotFound)?;
        Ok(OpenedProject {
            role: membership.role(),
            project,
        })
    }
}
