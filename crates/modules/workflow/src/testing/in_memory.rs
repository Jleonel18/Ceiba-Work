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
        state.events.extend_from_slice(events);
        Ok(SaveOutcome::Saved)
    }
}
