//! The bridges of the issues module: what it asks projects and workflow
//! about a project (D26, D40), what workflow asks it before removing a
//! status, and its reaction to the removal (D41).

use ceiba_issues::application::ports::{
    InitialStatus, IssueAction, IssueRepository, ProjectAccess, ProjectPermission, StorageError,
};
use ceiba_issues::application::{
    ConfirmStatusRetirement, ReleaseStatusRetirement, ReserveStatusRetirement,
    ReserveStatusRetirementError,
};
use ceiba_issues::domain::{
    AccountId, OrganizationId, ProjectId, ProjectKey, ReservationId, Status, StatusId,
};
use ceiba_kernel::{Clock, EventHandler, HandlerError, IdGenerator, Subscription};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectId as ProjectsProjectId,
};
use ceiba_workflow::application::FindInitialStatus;
use ceiba_workflow::application::ports::{
    Retirement, RetirementId, RetirementReservation, StatusRetirement,
    StorageError as WorkflowStorageError, WorkflowRepository,
};
use ceiba_workflow::domain::{
    ProjectId as WorkflowProjectId, StatusId as WorkflowStatusId, WorkflowEvent,
};

/// The reaction of issues to the removal of a status (D41).
pub const STATUS_RETIREMENT: Subscription = Subscription {
    name: "issues.status-retirement",
    kinds: &["StatusRemoved"],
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

fn workflow_error(error: StorageError) -> WorkflowStorageError {
    WorkflowStorageError {
        message: error.message,
    }
}

fn issues_place(project: WorkflowProjectId, status: WorkflowStatusId) -> (ProjectId, StatusId) {
    (
        ProjectId::new(project.as_id()),
        StatusId::new(status.as_id()),
    )
}

/// Workflow's [`StatusRetirement`] over issues' retirement use cases
/// (D41): the issues count the issues of the status and reserve it in one
/// atomic operation.
#[derive(Debug, Clone)]
pub struct IssuesStatusRetirement<R, C, G> {
    issues: R,
    clock: C,
    ids: G,
}

impl<R, C, G> IssuesStatusRetirement<R, C, G> {
    pub fn new(issues: R, clock: C, ids: G) -> Self {
        Self { issues, clock, ids }
    }
}

impl<R, C, G> StatusRetirement for IssuesStatusRetirement<R, C, G>
where
    R: IssueRepository + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    async fn reserve(
        &self,
        project: WorkflowProjectId,
        status: WorkflowStatusId,
    ) -> Result<Retirement, WorkflowStorageError> {
        let (project, status) = issues_place(project, status);
        let answer = ReserveStatusRetirement::new(&self.issues, &self.clock, &self.ids)
            .execute(project, status)
            .await;
        Ok(match answer {
            Ok(reserved) => Retirement::Reserved(RetirementReservation {
                id: RetirementId::new(reserved.reservation.as_id()),
                until: reserved.until,
            }),
            Err(ReserveStatusRetirementError::HasIssues) => Retirement::HasIssues,
            Err(ReserveStatusRetirementError::Changed) => Retirement::Changed,
            Err(ReserveStatusRetirementError::Storage(error)) => {
                return Err(workflow_error(error));
            }
        })
    }

    async fn release(
        &self,
        project: WorkflowProjectId,
        status: WorkflowStatusId,
        reservation: RetirementId,
    ) -> Result<(), WorkflowStorageError> {
        let (project, status) = issues_place(project, status);
        ReleaseStatusRetirement::new(&self.issues, &self.clock)
            .execute(project, status, ReservationId::new(reservation.as_id()))
            .await
            .map_err(workflow_error)
    }
}

/// The subscriber [`STATUS_RETIREMENT`]: with `StatusRemoved`, the mark of
/// the status becomes permanent. Repeating it changes nothing (D29).
#[derive(Debug)]
pub struct StatusRetirementReaction<R> {
    issues: R,
}

impl<R> StatusRetirementReaction<R> {
    pub fn new(issues: R) -> Self {
        Self { issues }
    }
}

impl<R> EventHandler<WorkflowEvent> for StatusRetirementReaction<R>
where
    R: IssueRepository + Sync,
{
    fn subscription(&self) -> Subscription {
        STATUS_RETIREMENT
    }

    async fn handle(&self, event: &WorkflowEvent) -> Result<(), HandlerError> {
        let WorkflowEvent::StatusRemoved {
            project_id,
            status_id,
            ..
        } = event
        else {
            // Not an event this subscriber asked for.
            return Ok(());
        };
        let (project, status) = issues_place(*project_id, *status_id);
        ConfirmStatusRetirement::new(&self.issues)
            .execute(project, status)
            .await
            .map_err(|error| HandlerError {
                message: format!(
                    "{} {}: storage failed: {}",
                    event.name(),
                    event.id(),
                    error.message
                ),
            })
    }
}
