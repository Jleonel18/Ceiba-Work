use super::ports::{ProjectRepository, StorageError};
use crate::domain::{OrganizationId, ProjectId, ProjectKey};

/// Query use case for the plugins that work on their own (E12-3, D74):
/// which project an identifier or a key is of. It has no actor: it is not a
/// person's request, and whoever shows the answer to someone asks first
/// whether they may see the project.
pub struct FindProject<'a, P> {
    projects: &'a P,
}

impl<'a, P: ProjectRepository> FindProject<'a, P> {
    pub fn new(projects: &'a P) -> Self {
        Self { projects }
    }

    /// Whether the organization has that project; one deleted is not.
    pub async fn exists(
        &self,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<bool, StorageError> {
        let found = self.projects.find_by_id(project).await?;
        Ok(found.is_some_and(|project| project.organization_id() == organization))
    }

    /// The project of the organization that has that key, or had it before
    /// (E2-4). Text that cannot be a key is of none.
    pub async fn with_key(
        &self,
        organization: OrganizationId,
        key: &str,
    ) -> Result<Option<ProjectId>, StorageError> {
        let Ok(key) = ProjectKey::new(key) else {
            return Ok(None);
        };
        let found = self.projects.find_by_key(organization, &key).await?;
        Ok(found.map(|project| project.id()))
    }
}
