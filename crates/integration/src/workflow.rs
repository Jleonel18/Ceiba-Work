//! The bridges of the workflow module: what it asks projects, its reaction
//! to the creation of a project (D24, D26, D37), and its reaction to a
//! removal of a status left halfway (D42).

use ceiba_kernel::{Clock, EventHandler, HandlerError, IdGenerator, Subscription};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectEvent, ProjectId as ProjectsProjectId, ProjectTemplate,
};
use ceiba_workflow::application::ports::{
    EventPublisher, ProjectAccess, ProjectPermission, StatusRetirement, StorageError,
    WorkflowAction, WorkflowRepository,
};
use ceiba_workflow::application::{
    PrepareProjectWorkflow, ProjectCreatedNotice, ResumeStatusRemoval, ResumeStatusRemovalError,
};
use ceiba_workflow::domain::{
    AccountId, OrganizationId, ProjectId, WorkflowEvent, WorkflowTemplate,
};

/// The reaction of workflow to a status that started to be removed (D42):
/// it ends the removal if whoever started it did not.
pub const STATUS_REMOVAL: Subscription = Subscription {
    name: "workflow.status-retirement",
    kinds: &["StatusRetiring"],
};

/// The reaction of workflow to the creation of a project (D37).
pub const WORKFLOW_FROM_TEMPLATE: Subscription = Subscription {
    name: "workflow.project-template",
    kinds: &["ProjectCreated"],
};

/// Workflow's [`ProjectAccess`] over projects' `CheckProjectPermission`:
/// the only place where the two modules' identifiers and actions are
/// converted. It holds what that use case needs: the projects and what
/// projects asks identity.
#[derive(Debug, Clone)]
pub struct ProjectsWorkflowAccess<P, O> {
    projects: P,
    organizations: O,
}

impl<P, O> ProjectsWorkflowAccess<P, O> {
    pub fn new(projects: P, organizations: O) -> Self {
        Self {
            projects,
            organizations,
        }
    }
}

impl<P, O> ProjectAccess for ProjectsWorkflowAccess<P, O>
where
    P: ProjectRepository + Sync,
    O: OrganizationAccess + Sync,
{
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: WorkflowAction,
    ) -> Result<ProjectPermission, StorageError> {
        let action = match action {
            WorkflowAction::View => ProjectAction::ViewProject,
            WorkflowAction::Configure => ProjectAction::ConfigureProject,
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

/// The subscriber [`WORKFLOW_FROM_TEMPLATE`]: with `ProjectCreated`,
/// prepares the workflow of the project from its template and in its
/// language. Repeating it changes nothing (D29).
#[derive(Debug)]
pub struct ProjectTemplateReaction<W, E, C, G> {
    workflows: W,
    events: E,
    clock: C,
    ids: G,
}

impl<W, E, C, G> ProjectTemplateReaction<W, E, C, G> {
    pub fn new(workflows: W, events: E, clock: C, ids: G) -> Self {
        Self {
            workflows,
            events,
            clock,
            ids,
        }
    }
}

impl<W, E, C, G> EventHandler<ProjectEvent> for ProjectTemplateReaction<W, E, C, G>
where
    W: WorkflowRepository + Sync,
    E: EventPublisher + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    fn subscription(&self) -> Subscription {
        WORKFLOW_FROM_TEMPLATE
    }

    async fn handle(&self, event: &ProjectEvent) -> Result<(), HandlerError> {
        let ProjectEvent::ProjectCreated {
            project_id,
            organization_id,
            template,
            language,
            account_id,
            ..
        } = event
        else {
            // Not an event this subscriber asked for.
            return Ok(());
        };
        let notice = ProjectCreatedNotice {
            project: ProjectId::new(project_id.as_id()),
            organization: OrganizationId::new(organization_id.as_id()),
            template: match template {
                ProjectTemplate::Scrum => WorkflowTemplate::Scrum,
                ProjectTemplate::Kanban => WorkflowTemplate::Kanban,
                ProjectTemplate::BugTracking => WorkflowTemplate::BugTracking,
            },
            language: Some(*language),
            creator: AccountId::new(account_id.as_id()),
        };
        PrepareProjectWorkflow::new(&self.workflows, &self.events, &self.clock, &self.ids)
            .execute(notice)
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

/// The subscriber [`STATUS_REMOVAL`]: with `StatusRetiring`, ends that
/// removal with `ResumeStatusRemoval`, as the actor who started it (D42).
/// If the status is no longer retiring with that mark, the removal already
/// ended and nothing happens, so repeating it changes nothing (D29). A
/// failure leaves the event pending, and the delivery tries again later:
/// no removal stays halfway.
#[derive(Debug)]
pub struct StatusRemovalReaction<W, R, E, C, G> {
    workflows: W,
    retirement: R,
    events: E,
    clock: C,
    ids: G,
}

impl<W, R, E, C, G> StatusRemovalReaction<W, R, E, C, G> {
    pub fn new(workflows: W, retirement: R, events: E, clock: C, ids: G) -> Self {
        Self {
            workflows,
            retirement,
            events,
            clock,
            ids,
        }
    }
}

impl<W, R, E, C, G> EventHandler<WorkflowEvent> for StatusRemovalReaction<W, R, E, C, G>
where
    W: WorkflowRepository + Sync,
    R: StatusRetirement + Sync,
    E: EventPublisher + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    fn subscription(&self) -> Subscription {
        STATUS_REMOVAL
    }

    async fn handle(&self, event: &WorkflowEvent) -> Result<(), HandlerError> {
        let WorkflowEvent::StatusRetiring {
            project_id,
            status_id,
            mark,
            account_id,
            ..
        } = event
        else {
            // Not an event this subscriber asked for.
            return Ok(());
        };
        ResumeStatusRemoval::new(
            &self.workflows,
            &self.retirement,
            &self.events,
            &self.clock,
            &self.ids,
        )
        .execute(*account_id, *project_id, *status_id, *mark)
        .await
        .map(|_| ())
        .map_err(|error| {
            let reason = match error {
                ResumeStatusRemovalError::Changed => "the workflow kept changing".to_owned(),
                ResumeStatusRemovalError::NotPrepared => "the workflow is not prepared".to_owned(),
                ResumeStatusRemovalError::Storage(error) => {
                    format!("storage failed: {}", error.message)
                }
            };
            HandlerError {
                message: format!("{} {}: {reason}", event.name(), event.id()),
            }
        })
    }
}
