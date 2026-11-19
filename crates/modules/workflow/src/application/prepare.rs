use ceiba_kernel::{Clock, IdGenerator, Language};

use super::ports::{EventPublisher, SaveNewOutcome, StorageError, WorkflowRepository};
use crate::domain::{AccountId, OrganizationId, ProjectId, Workflow, WorkflowTemplate};

/// What this module needs from a `ProjectCreated` event (D24). The
/// composition root reads it from the event of the projects module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectCreatedNotice {
    pub project: ProjectId,
    pub organization: OrganizationId,
    pub template: WorkflowTemplate,
    /// The language the project was created in (D37); `None` for events
    /// stored before it was carried, which get the Spanish names.
    pub language: Option<Language>,
    /// Who created the project.
    pub creator: AccountId,
}

/// Reaction to `ProjectCreated`: prepares the workflow of the new project
/// from its template (D24, D37). It can be repeated without effect, as
/// every reaction must (D29): a project that already has its workflow keeps
/// it as it is.
pub struct PrepareProjectWorkflow<'a, W, E, C, G> {
    workflows: &'a W,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, W, E, C, G> PrepareProjectWorkflow<'a, W, E, C, G>
where
    W: WorkflowRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(workflows: &'a W, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            workflows,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(&self, notice: ProjectCreatedNotice) -> Result<(), StorageError> {
        if self.workflows.find(notice.project).await?.is_some() {
            return Ok(());
        }
        let (workflow, event) = Workflow::from_template(
            notice.project,
            notice.organization,
            notice.template,
            notice.language.unwrap_or_default(),
            || self.ids.generate(),
            self.ids.generate(),
            notice.creator,
            self.clock.now(),
        );
        let outcome = self
            .workflows
            .save_new(&workflow, std::slice::from_ref(&event))
            .await?;
        if outcome == SaveNewOutcome::Saved {
            // The event is already stored with the workflow; telling the
            // others is best effort, as in the other modules.
            let _ = self.events.publish(event).await;
        }
        Ok(())
    }
}
