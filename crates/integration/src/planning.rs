//! The bridge from planning's project-access port to projects' permission
//! check.

use ceiba_planning::application::ports::{
    PlanningAction, ProjectAccess, ProjectPermission, StorageError,
};
use ceiba_planning::domain::{AccountId, OrganizationId, ProjectId};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectId as ProjectsProjectId,
};

/// Planning's [`ProjectAccess`] over projects' `CheckProjectPermission`.
#[derive(Debug, Clone)]
pub struct ProjectsPlanningAccess<P, O> {
    projects: P,
    organizations: O,
}

impl<P, O> ProjectsPlanningAccess<P, O> {
    pub fn new(projects: P, organizations: O) -> Self {
        Self {
            projects,
            organizations,
        }
    }
}

impl<P, O> ProjectAccess for ProjectsPlanningAccess<P, O>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: PlanningAction,
    ) -> Result<ProjectPermission, StorageError> {
        let action = match action {
            PlanningAction::View => ProjectAction::ViewProject,
            PlanningAction::Manage => ProjectAction::ManagePlanning,
        };
        let answer = CheckProjectPermission::new(&self.projects, &self.organizations)
            .execute(
                ProjectsAccountId::new(actor.as_id()),
                ProjectsOrganizationId::new(organization.as_id()),
                ProjectsProjectId::new(project.as_id()),
                action,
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
