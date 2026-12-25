use std::sync::{Arc, Mutex, MutexGuard};

use ceiba_kernel::Id;

use crate::application::ports::{
    SavedSprintClose, SavedSprintEdit, SavedSprintStart, SprintRepository, StorageError,
};
use crate::domain::{ProjectId, Sprint, SprintEvent, SprintId, SprintState};

#[derive(Debug, Default)]
struct State {
    sprints: Vec<Sprint>,
    events: Vec<SprintEvent>,
    /// What someone else saves just before the next close.
    before_close: Option<(Sprint, SprintEvent)>,
}

/// Sprint repository kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemorySprintRepository {
    state: Arc<Mutex<State>>,
}

impl InMemorySprintRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Someone else starts a sprint just before the next close is saved: it
    /// is stored then, whatever whoever closes read before.
    pub fn start_before_the_next_close(&self, started: Sprint, event: SprintEvent) {
        self.state().before_close = Some((started, event));
    }

    /// Every event stored with a sprint, in storage order.
    pub fn stored_events(&self) -> Vec<SprintEvent> {
        self.state().events.clone()
    }

    /// Identifiers of every event stored with a sprint.
    pub fn stored_event_ids(&self) -> Vec<Id> {
        self.state().events.iter().map(SprintEvent::id).collect()
    }
}

impl SprintRepository for InMemorySprintRepository {
    async fn create(&self, sprint: Sprint, event: SprintEvent) -> Result<(), StorageError> {
        let mut state = self.state();
        state.sprints.push(sprint);
        state.events.push(event);
        Ok(())
    }

    async fn find(&self, sprint: SprintId) -> Result<Option<Sprint>, StorageError> {
        Ok(self
            .state()
            .sprints
            .iter()
            .find(|stored| stored.id() == sprint)
            .cloned())
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Sprint>, StorageError> {
        let mut sprints: Vec<_> = self
            .state()
            .sprints
            .iter()
            .filter(|sprint| sprint.project_id() == project)
            .cloned()
            .collect();
        sprints.sort_by_key(|sprint| (sprint.created_at(), sprint.id()));
        Ok(sprints)
    }

    async fn edit(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        event: SprintEvent,
    ) -> Result<SavedSprintEdit, StorageError> {
        let mut state = self.state();
        let Some(index) = state
            .sprints
            .iter()
            .position(|stored| stored.id() == sprint.id())
        else {
            return Err(StorageError {
                message: "the sprint is not stored".to_owned(),
            });
        };
        if state.sprints[index].revision() != expected_revision {
            return Ok(SavedSprintEdit::ChangedMeanwhile);
        }
        state.sprints[index] = sprint.clone();
        state.events.push(event);
        Ok(SavedSprintEdit::Saved(Box::new(sprint)))
    }

    async fn start(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        parallel: bool,
        event: SprintEvent,
    ) -> Result<SavedSprintStart, StorageError> {
        let mut state = self.state();
        // Same order as the SQL adapters: an old revision is answered
        // before looking at the other sprints.
        let Some(index) = state
            .sprints
            .iter()
            .position(|stored| stored.id() == sprint.id())
        else {
            return Err(StorageError {
                message: "the sprint is not stored".to_owned(),
            });
        };
        if state.sprints[index].revision() != expected_revision {
            return Ok(SavedSprintStart::ChangedMeanwhile);
        }
        if !parallel
            && state.sprints.iter().any(|stored| {
                stored.id() != sprint.id()
                    && stored.project_id() == sprint.project_id()
                    && stored.state() == SprintState::Active
            })
        {
            return Ok(SavedSprintStart::AnotherSprintActive);
        }
        state.sprints[index] = sprint.clone();
        state.events.push(event);
        Ok(SavedSprintStart::Saved(Box::new(sprint)))
    }

    async fn close(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        move_to: Option<SprintId>,
        event: SprintEvent,
    ) -> Result<SavedSprintClose, StorageError> {
        let mut state = self.state();
        if let Some((started, event)) = state.before_close.take() {
            for stored in &mut state.sprints {
                if stored.id() == started.id() {
                    *stored = started.clone();
                }
            }
            state.events.push(event);
        }
        let Some(index) = state
            .sprints
            .iter()
            .position(|stored| stored.id() == sprint.id())
        else {
            return Err(StorageError {
                message: "the sprint is not stored".to_owned(),
            });
        };
        if state.sprints[index].revision() != expected_revision {
            return Ok(SavedSprintClose::ChangedMeanwhile);
        }
        // The sprint being closed is not planned either.
        if let Some(destination) = move_to
            && !state.sprints.iter().any(|stored| {
                stored.id() == destination
                    && stored.project_id() == sprint.project_id()
                    && stored.state() == SprintState::Planned
            })
        {
            return Ok(SavedSprintClose::DestinationNotPlanned);
        }
        state.sprints[index] = sprint.clone();
        state.events.push(event);
        Ok(SavedSprintClose::Saved(Box::new(sprint)))
    }
}
