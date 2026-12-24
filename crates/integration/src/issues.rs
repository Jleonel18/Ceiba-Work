//! The bridges of the issues module: what it asks projects and workflow
//! about a project (D26, D40), what workflow asks it while removing a
//! status (D42), and its copy of the writers of each project, kept from
//! the membership events of projects (D46).

use ceiba_issues::application::ports::{
    InitialStatus, IssueAction, IssueRepository, ProjectAccess, ProjectPermission, ProjectWriters,
    StatusInWorkflow, StorageError, WorkflowStatus,
};
use ceiba_issues::application::{RecordWriter, RetireStatus};
use ceiba_issues::domain::{
    AccountId, OrganizationId, ProjectId, ProjectKey, RetireAnswer, RetirementMark, Status,
    StatusId,
};
use ceiba_kernel::{EventHandler, HandlerError, Subscription};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectEvent, ProjectId as ProjectsProjectId,
};
use ceiba_workflow::application::ports::{
    Retirement, StatusRetirement, StorageError as WorkflowStorageError, WorkflowRepository,
};
use ceiba_workflow::application::{FindInitialStatus, FindStatus};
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
            IssueAction::Delete => ProjectAction::DeleteIssues,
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

/// Issues' [`ProjectWriters`] over projects' `CheckProjectPermission`, in
/// the organization of the project (D46): the same answer an actor gets
/// when asked for [`IssueAction::Write`]. A project that does not exist
/// any more has no writers.
impl<P, O> ProjectWriters for ProjectsIssueAccess<P, O>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    async fn may_write(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<bool, StorageError> {
        let found = self
            .projects
            .find_by_id(ProjectsProjectId::new(project.as_id()))
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })?;
        let Some(found) = found else {
            return Ok(false);
        };
        let organization = OrganizationId::new(found.organization_id().as_id());
        Ok(matches!(
            self.permission(account, organization, project, IssueAction::Write)
                .await?,
            ProjectPermission::Allowed { .. }
        ))
    }
}

/// The reaction of issues to the membership events of projects: it keeps
/// its copy of the writers of each project (D46).
pub const PROJECT_WRITERS: Subscription = Subscription {
    name: "issues.project-writers",
    kinds: &[
        "ProjectCreated",
        "MemberAdded",
        "MemberRoleChanged",
        "MemberRemoved",
    ],
};

/// The subscriber [`PROJECT_WRITERS`]: with each event that may change who
/// writes in a project, records in the copy what projects answers now about
/// that account in that project ([`RecordWriter`]). It reads the current
/// answer and not the event, so the order of the events does not matter
/// and repeating it changes nothing (D29). Expelling someone from the
/// organization reaches it through the `MemberRemoved` of the cleanup
/// (D25).
#[derive(Debug)]
pub struct ProjectWritersReaction<R, W> {
    issues: R,
    writers: W,
}

impl<R, W> ProjectWritersReaction<R, W> {
    pub fn new(issues: R, writers: W) -> Self {
        Self { issues, writers }
    }
}

impl<R, W> EventHandler<ProjectEvent> for ProjectWritersReaction<R, W>
where
    R: IssueRepository + Sync,
    W: ProjectWriters + Sync,
{
    fn subscription(&self) -> Subscription {
        PROJECT_WRITERS
    }

    async fn handle(&self, event: &ProjectEvent) -> Result<(), HandlerError> {
        let (project, account) = match event {
            ProjectEvent::ProjectCreated {
                project_id,
                account_id,
                ..
            }
            | ProjectEvent::MemberAdded {
                project_id,
                account_id,
                ..
            }
            | ProjectEvent::MemberRoleChanged {
                project_id,
                account_id,
                ..
            }
            | ProjectEvent::MemberRemoved {
                project_id,
                account_id,
                ..
            } => (*project_id, *account_id),
            // Not an event this subscriber asked for.
            ProjectEvent::ProjectCodeRegenerated { .. }
            | ProjectEvent::ProjectEdited { .. }
            | ProjectEvent::ProjectRulesChanged { .. }
            | ProjectEvent::ProjectDeleted { .. } => return Ok(()),
        };
        RecordWriter::new(&self.issues, &self.writers)
            .execute(
                ProjectId::new(project.as_id()),
                AccountId::new(account.as_id()),
            )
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

/// Issues' [`WorkflowStatus`] over workflow's `FindStatus` (E4-3, D47): what
/// a status is in the workflow of a project before an issue moves to it.
#[derive(Debug, Clone)]
pub struct WorkflowStatuses<W> {
    workflows: W,
}

impl<W> WorkflowStatuses<W> {
    pub fn new(workflows: W) -> Self {
        Self { workflows }
    }
}

impl<W> WorkflowStatus for WorkflowStatuses<W>
where
    W: WorkflowRepository + Sync,
{
    async fn find(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<StatusInWorkflow, StorageError> {
        let found = FindStatus::new(&self.workflows)
            .execute(
                WorkflowProjectId::new(project.as_id()),
                WorkflowStatusId::new(status.as_id()),
            )
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })?;
        Ok(match found {
            None => StatusInWorkflow::Missing,
            Some(found) => {
                let retiring = found.is_retiring();
                let status = Status {
                    id: StatusId::new(found.id().as_id()),
                    name: found.name().as_str().to_owned(),
                };
                if retiring {
                    StatusInWorkflow::Retiring(status)
                } else {
                    StatusInWorkflow::Offered(status)
                }
            }
        })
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
