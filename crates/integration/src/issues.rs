//! The bridges of the issues module: what it asks projects and workflow
//! about a project (D26, D40), and what workflow asks it while removing a
//! status (D42).

use ceiba_issues::application::RetireStatus;
use ceiba_issues::application::ports::{
    InitialStatus, IssueAction, IssueRepository, ProjectAccess, ProjectPermission, StorageError,
};
use ceiba_issues::domain::{
    AccountId, OrganizationId, ProjectId, ProjectKey, RetireAnswer, RetirementMark, Status,
    StatusId,
};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectId as ProjectsProjectId,
};
use ceiba_workflow::application::FindInitialStatus;
use ceiba_workflow::application::ports::{
    Retirement, StatusRetirement, StorageError as WorkflowStorageError, WorkflowRepository,
};
use ceiba_workflow::domain::{
    ProjectId as WorkflowProjectId, RetirementMark as WorkflowMark, StatusId as WorkflowStatusId,
};

/// Issues' [`ProjectAccess`] over projects' `CheckProjectPermission`: the
/// only place where the two modules' identifiers and actions are
/// converted. It holds what that use case needs: the projects and what
/// projects asks identity.
#[derive(Debug, Clone)]
pub struct ProjectsIssueAccess<P, O> {
    projects: P,
    organizations: O,
}

impl<P, O> ProjectsIssueAccess<P, O> {
    pub fn new(projects: P, organizations: O) -> Self {
        Self {
            projects,
            organizations,
        }
    }
}

impl<P, O> ProjectAccess for ProjectsIssueAccess<P, O>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: IssueAction,
    ) -> Result<ProjectPermission, StorageError> {
        let action = match action {
            IssueAction::View => ProjectAction::ViewProject,
            IssueAction::Write => ProjectAction::WriteIssues,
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
            ProjectsAnswer::Allowed { key, .. } => ProjectPermission::Allowed {
                key: ProjectKey::new(key.as_str()),
            },
            ProjectsAnswer::NotAllowed => ProjectPermission::NotAllowed,
            ProjectsAnswer::NotFound => ProjectPermission::NotFound,
        })
    }
}

/// Issues' [`InitialStatus`] over workflow's `FindInitialStatus` (D40).
#[derive(Debug, Clone)]
pub struct WorkflowInitialStatus<W> {
    workflows: W,
}

impl<W> WorkflowInitialStatus<W> {
    pub fn new(workflows: W) -> Self {
        Self { workflows }
    }
}

impl<W> InitialStatus for WorkflowInitialStatus<W>
where
    W: WorkflowRepository + Sync,
{
    async fn of(&self, project: ProjectId) -> Result<Option<Status>, StorageError> {
        let status = FindInitialStatus::new(&self.workflows)
            .execute(WorkflowProjectId::new(project.as_id()))
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })?;
        Ok(status.map(|status| Status {
            id: StatusId::new(status.id().as_id()),
            name: status.name().as_str().to_owned(),
        }))
    }
}

/// Workflow's [`StatusRetirement`] over issues' `RetireStatus` (D42): the
/// issues module counts the issues of the status and decides for the mark in
/// one atomic operation.
#[derive(Debug, Clone)]
pub struct IssuesStatusRetirement<R> {
    issues: R,
}

impl<R> IssuesStatusRetirement<R> {
    pub fn new(issues: R) -> Self {
        Self { issues }
    }
}

impl<R> StatusRetirement for IssuesStatusRetirement<R>
where
    R: IssueRepository + Sync,
{
    async fn retire(
        &self,
        project: WorkflowProjectId,
        status: WorkflowStatusId,
        mark: WorkflowMark,
    ) -> Result<Retirement, WorkflowStorageError> {
        let answer = RetireStatus::new(&self.issues)
            .execute(
                ProjectId::new(project.as_id()),
                StatusId::new(status.as_id()),
                RetirementMark::new(mark.revision()),
            )
            .await
            .map_err(|error| WorkflowStorageError {
                message: error.message,
            })?;
        Ok(match answer {
            RetireAnswer::Retired => Retirement::Retired,
            RetireAnswer::HasIssues => Retirement::HasIssues,
            RetireAnswer::Superseded => Retirement::Superseded,
        })
    }
}
