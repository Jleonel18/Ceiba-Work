//! The bridges of the planning module: its project-access port over
//! projects' permission check, and what issues asks it about a sprint
//! (E6-2, D55).

use ceiba_issues::application::ports::{
    DoneStatuses, EventPublisher as IssuesEventPublisher, IssueRepository, PlanningSprint,
    SprintInPlanning, StorageError as IssuesStorageError,
};
use ceiba_issues::application::{ClosedSprint, ReleaseClosedSprint};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, OrganizationId as IssuesOrganizationId,
    ProjectId as IssuesProjectId, SprintId as IssuesSprintId, StatusId as IssuesStatusId,
};
use ceiba_kernel::{EventHandler, HandlerError, IdGenerator, Subscription};
use ceiba_planning::application::FindSprint;
use ceiba_planning::application::ports::{
    PlanningAction, ProjectAccess, ProjectPermission, SprintRepository, StorageError,
};
use ceiba_planning::domain::{
    AccountId, OrganizationId, ProjectId, SprintEvent, SprintId, SprintState,
};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectId as ProjectsProjectId,
};
use ceiba_workflow::application::FindDoneStatuses;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::ProjectId as WorkflowProjectId;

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

/// Issues' [`DoneStatuses`] over workflow's `FindDoneStatuses` (E6-3, D56):
/// which statuses mean that an issue is finished when its sprint closes.
#[derive(Debug, Clone)]
pub struct WorkflowDoneStatuses<W> {
    workflows: W,
}

impl<W> WorkflowDoneStatuses<W> {
    pub fn new(workflows: W) -> Self {
        Self { workflows }
    }
}

impl<W> DoneStatuses for WorkflowDoneStatuses<W>
where
    W: WorkflowRepository + Sync,
{
    async fn of(
        &self,
        project: IssuesProjectId,
    ) -> Result<Vec<IssuesStatusId>, IssuesStorageError> {
        let done = FindDoneStatuses::new(&self.workflows)
            .execute(WorkflowProjectId::new(project.as_id()))
            .await
            .map_err(|error| IssuesStorageError {
                message: error.message,
            })?;
        Ok(done
            .into_iter()
            .map(|status| IssuesStatusId::new(status.as_id()))
            .collect())
    }
}

/// The reaction of issues to a closed sprint (E6-3, D56).
pub const SPRINT_CLOSED: Subscription = Subscription {
    name: "issues.sprint-closed",
    kinds: &["SprintClosed"],
};

/// The subscriber [`SPRINT_CLOSED`]: with each `SprintClosed`, issues moves
/// the unfinished issues of the sprint where planning said, and records the
/// closing so that no issue goes to that sprint afterwards
/// ([`ReleaseClosedSprint`]). Repeating it changes nothing (D29).
#[derive(Debug)]
pub struct SprintClosedReaction<R, D, E, G> {
    issues: R,
    done: D,
    events: E,
    ids: G,
}

impl<R, D, E, G> SprintClosedReaction<R, D, E, G> {
    pub fn new(issues: R, done: D, events: E, ids: G) -> Self {
        Self {
            issues,
            done,
            events,
            ids,
        }
    }
}

impl<R, D, E, G> EventHandler<SprintEvent> for SprintClosedReaction<R, D, E, G>
where
    R: IssueRepository + Sync,
    D: DoneStatuses + Sync,
    E: IssuesEventPublisher + Sync,
    G: IdGenerator + Sync,
{
    fn subscription(&self) -> Subscription {
        SPRINT_CLOSED
    }

    async fn handle(&self, event: &SprintEvent) -> Result<(), HandlerError> {
        let SprintEvent::SprintClosed {
            organization_id,
            project_id,
            sprint_id,
            move_to,
            account_id,
            occurred_at,
            ..
        } = event
        else {
            // Not an event this subscriber asked for.
            return Ok(());
        };
        ReleaseClosedSprint::new(&self.issues, &self.done, &self.events, &self.ids)
            .execute(ClosedSprint {
                organization: IssuesOrganizationId::new(organization_id.as_id()),
                project: IssuesProjectId::new(project_id.as_id()),
                sprint: IssuesSprintId::new(sprint_id.as_id()),
                move_to: move_to.map(|sprint| IssuesSprintId::new(sprint.as_id())),
                actor: IssuesAccountId::new(account_id.as_id()),
                occurred_at: *occurred_at,
            })
            .await
            .map(|_| ())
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
