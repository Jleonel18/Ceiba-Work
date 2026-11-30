//! The bridges of the planning module: its project-access port over
//! projects' permission check, and what issues asks it about a sprint
//! (E6-2, D55).

use ceiba_issues::application::ports::{
    PlanningSprint, SprintInPlanning, StorageError as IssuesStorageError,
};
use ceiba_issues::domain::{ProjectId as IssuesProjectId, SprintId as IssuesSprintId};
use ceiba_planning::application::FindSprint;
use ceiba_planning::application::ports::{
    PlanningAction, ProjectAccess, ProjectPermission, SprintRepository, StorageError,
};
use ceiba_planning::domain::{AccountId, OrganizationId, ProjectId, SprintId, SprintState};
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

/// Issues' [`PlanningSprint`] over planning's `FindSprint` (E6-2, D55): what
/// a sprint is in the planning of a project before an issue goes to it.
#[derive(Debug, Clone)]
pub struct PlanningSprints<S> {
    sprints: S,
}

impl<S> PlanningSprints<S> {
    pub fn new(sprints: S) -> Self {
        Self { sprints }
    }
}

impl<S> PlanningSprint for PlanningSprints<S>
where
    S: SprintRepository + Sync,
{
    async fn find(
        &self,
        project: IssuesProjectId,
        sprint: IssuesSprintId,
    ) -> Result<SprintInPlanning, IssuesStorageError> {
        let found = FindSprint::new(&self.sprints)
            .execute(
                ProjectId::new(project.as_id()),
                SprintId::new(sprint.as_id()),
            )
            .await
            .map_err(|error| IssuesStorageError {
                message: error.message,
            })?;
        Ok(match found.map(|sprint| sprint.state()) {
            None => SprintInPlanning::Missing,
            Some(SprintState::Closed) => SprintInPlanning::Closed,
            Some(SprintState::Planned | SprintState::Active) => SprintInPlanning::Open,
        })
    }
}
