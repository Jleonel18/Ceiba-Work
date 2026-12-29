use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;

use ceiba_kernel::Id;

use crate::application::ports::{SaveNewOutcome, SaveOutcome, StorageError, WorkflowRepository};
use crate::domain::{ProjectId, Workflow, WorkflowEvent};

/// Hands control to the other tasks once, as a real database call would.
/// Without it two saves "at the same time" would run one after the other
/// and no scenario could catch a race.
async fn yield_now() {
    let mut yielded = false;
    poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

#[derive(Debug, Default)]
struct State {
    workflows: Vec<Workflow>,
    events: Vec<WorkflowEvent>,
    /// The next save fails with this message, as a database would.
    failing_save: Option<String>,
    /// Another change of this project is saved right before the next save.
    change_before_save: Option<ProjectId>,
    /// Right after the next save, a status it left retiring comes back to
    /// the workflow, as the reaction to `StatusRetiring` would bring it back
    /// for a mark with issues (D42), by this actor.
    cancel_after_save: Option<crate::domain::AccountId>,
}

/// Workflow repository kept in memory, for tests. Clones share the same
/// storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryWorkflowRepository {
    state: Arc<Mutex<State>>,
}

impl InMemoryWorkflowRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// Every stored event, in the order they were stored.
    pub fn stored_events(&self) -> Vec<WorkflowEvent> {
        self.state().events.clone()
    }

    /// The identifiers of every stored event.
    pub fn stored_event_ids(&self) -> Vec<Id> {
        self.state().events.iter().map(WorkflowEvent::id).collect()
    }

    /// The next [`WorkflowRepository::save`] fails with this message and
    /// stores nothing, as when the database is down.
    pub fn fail_next_save(&self, message: &str) {
        self.state().failing_save = Some(message.to_owned());
    }

    /// Right after the next save, every status it left retiring comes back
    /// to the workflow, with its `StatusRetirementCancelled`: the reaction to
    /// `StatusRetiring` ran before the request could read the workflow
    /// again (D42).
    pub fn cancel_after_next_save(&self, actor: crate::domain::AccountId) {
        self.state().cancel_after_save = Some(actor);
    }

    /// Another change of the workflow of the project is saved right before
    /// the next save: that save is stale.
    pub fn change_before_next_save(&self, project: ProjectId) {
        self.state().change_before_save = Some(project);
    }

    /// Another change of the workflow of the project was saved: its stored
    /// revision goes up, so a save of the revision read before is stale.
    pub fn change_meanwhile(&self, project: ProjectId) {
        Self::bump(&mut self.state(), project);
    }

    fn bump(state: &mut State, project: ProjectId) {
        let stored = state
            .workflows
            .iter_mut()
            .find(|stored| stored.project_id() == project)
            .expect("a stored workflow");
        *stored = Workflow::restore(
            stored.project_id(),
            stored.organization_id(),
            stored.statuses().to_vec(),
            stored.column_runs().to_vec(),
            stored.default_done(),
            stored.board_mode(),
            stored.revision() + 1,
            stored.created_at(),
            stored.updated_at(),
        )
        .expect("stored columns");
    }
}

impl WorkflowRepository for InMemoryWorkflowRepository {
    async fn save_new(
        &self,
        workflow: &Workflow,
        events: &[WorkflowEvent],
    ) -> Result<SaveNewOutcome, StorageError> {
        yield_now().await;
        let mut state = self.state();
        if state
            .workflows
            .iter()
            .any(|stored| stored.project_id() == workflow.project_id())
        {
            return Ok(SaveNewOutcome::AlreadyExists);
        }
        state.workflows.push(workflow.clone());
        state.events.extend_from_slice(events);
        Ok(SaveNewOutcome::Saved)
    }

    async fn find(&self, project: ProjectId) -> Result<Option<Workflow>, StorageError> {
        yield_now().await;
        Ok(self
            .state()
            .workflows
            .iter()
            .find(|stored| stored.project_id() == project)
            .cloned())
    }

    async fn save(
        &self,
        workflow: &Workflow,
        events: &[WorkflowEvent],
    ) -> Result<SaveOutcome, StorageError> {
        yield_now().await;
        let mut state = self.state();
        if let Some(message) = state.failing_save.take() {
            return Err(StorageError { message });
        }
        if state.change_before_save == Some(workflow.project_id()) {
            state.change_before_save = None;
            Self::bump(&mut state, workflow.project_id());
        }
        let cancel = state.cancel_after_save.take();
        let Some(stored) = state
            .workflows
            .iter_mut()
            .find(|stored| stored.project_id() == workflow.project_id())
        else {
            return Err(StorageError {
                message: "the workflow is not stored".to_owned(),
            });
        };
        if stored.revision() + 1 != workflow.revision() {
            return Ok(SaveOutcome::Stale);
        }
        *stored = workflow.clone();
        let mut cancelled = Vec::new();
        if let Some(actor) = cancel {
            let retiring: Vec<_> = stored
                .statuses()
                .iter()
                .filter_map(|status| status.retiring().map(|mark| (status.id(), mark)))
                .collect();
            for (status, mark) in retiring {
                let change = crate::domain::Change {
                    event_id: Id::new_v7(stored.updated_at()),
                    actor,
                    now: stored.updated_at(),
                };
                if let Ok(event) = stored.cancel_removal(status, mark, change) {
                    cancelled.push(event);
                }
            }
        }
        state.events.extend_from_slice(events);
        state.events.extend(cancelled);
        Ok(SaveOutcome::Saved)
    }
}
