//! The bridges of the workflow module: what it asks projects, and its
//! reaction to the creation of a project (D24, D26, D37).

use ceiba_kernel::{Clock, EventHandler, HandlerError, IdGenerator, Subscription};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};
use ceiba_projects::application::{CheckProjectPermission, ProjectPermission as ProjectsAnswer};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectAction,
    ProjectEvent, ProjectId as ProjectsProjectId, ProjectTemplate,
};
use ceiba_workflow::application::ports::{
    EventPublisher, ProjectAccess, ProjectPermission, StorageError, WorkflowAction,
    WorkflowRepository,
};
use ceiba_workflow::application::{PrepareProjectWorkflow, ProjectCreatedNotice};
use ceiba_workflow::domain::{AccountId, OrganizationId, ProjectId, WorkflowTemplate};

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
