//! The bridge of the insights module (E10-2): its project-access port over
//! projects' permission check.

use ceiba_insights::application::ports::{ProjectAccess, ProjectPermission, StorageError};
use ceiba_insights::domain::{AccountId, OrganizationId, ProjectId};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectId as ProjectsProjectId,
};

/// Insights' [`ProjectAccess`] over projects' `CheckProjectPermission`.
#[derive(Debug, Clone)]
pub struct ProjectsInsightsAccess<P, O> {
    projects: P,
    organizations: O,
}

impl<P, O> ProjectsInsightsAccess<P, O> {
    pub fn new(projects: P, organizations: O) -> Self {
        Self {
            projects,
            organizations,
        }
    }
}

impl<P, O> ProjectAccess for ProjectsInsightsAccess<P, O>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    async fn may_view(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ProjectPermission, StorageError> {
        let answer = CheckProjectPermission::new(&self.projects, &self.organizations)
            .execute(
                ProjectsAccountId::new(actor.as_id()),
                ProjectsOrganizationId::new(organization.as_id()),
                ProjectsProjectId::new(project.as_id()),
                ProjectAction::ViewProject,
            )
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })?;
        Ok(match answer {
            ProjectsAnswer::Allowed { .. } => ProjectPermission::Allowed,
            ProjectsAnswer::NotAllowed => ProjectPermission::NotAllowed,
            ProjectsAnswer::NotFound => ProjectPermission::NotFound,
        })
    }
}
