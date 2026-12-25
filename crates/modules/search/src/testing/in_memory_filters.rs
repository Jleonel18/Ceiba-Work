use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::application::ports::{
    FilterEventPublisher, FilterSave, SavedFilterRepository, StorageError,
};
use crate::domain::{
    AccountId, FilterEvent, FilterId, MAX_FILTERS_PER_OWNER, ProjectId, SavedFilter,
};

#[derive(Debug, Default)]
struct State {
    filters: Vec<SavedFilter>,
    events: Vec<FilterEvent>,
}

/// Saved filters kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemorySavedFilterRepository {
    state: Arc<Mutex<State>>,
}

impl InMemorySavedFilterRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Every event stored with a filter, in storage order.
    pub fn stored_events(&self) -> Vec<FilterEvent> {
        self.state().events.clone()
    }
}

impl SavedFilterRepository for InMemorySavedFilterRepository {
    async fn create(
        &self,
        filter: SavedFilter,
        event: FilterEvent,
    ) -> Result<FilterSave, StorageError> {
        let mut state = self.state();
        let held = state
            .filters
            .iter()
            .filter(|stored| {
                stored.project_id() == filter.project_id() && stored.owner_id() == filter.owner_id()
            })
            .count();
        if held >= MAX_FILTERS_PER_OWNER {
            return Ok(FilterSave::TooMany);
        }
        state.filters.push(filter.clone());
        state.events.push(event);
        Ok(FilterSave::Saved(Box::new(filter)))
    }

    async fn find(&self, filter: FilterId) -> Result<Option<SavedFilter>, StorageError> {
        Ok(self
            .state()
            .filters
            .iter()
            .find(|stored| stored.id() == filter)
            .cloned())
    }

    async fn list(
        &self,
        project: ProjectId,
        viewer: AccountId,
    ) -> Result<Vec<SavedFilter>, StorageError> {
        Ok(self
            .state()
            .filters
            .iter()
            .filter(|filter| filter.project_id() == project && filter.is_visible_to(viewer))
            .cloned()
            .collect())
    }

    async fn save(
        &self,
        filter: SavedFilter,
        expected_revision: u64,
        event: FilterEvent,
    ) -> Result<FilterSave, StorageError> {
        let mut state = self.state();
        let Some(index) = state.filters.iter().position(|stored| {
            stored.id() == filter.id() && stored.revision() == expected_revision
        }) else {
            return Ok(FilterSave::ChangedMeanwhile);
        };
        state.filters[index] = filter.clone();
        state.events.push(event);
        Ok(FilterSave::Saved(Box::new(filter)))
    }

    async fn delete(
        &self,
        filter: FilterId,
        expected_revision: u64,
        event: FilterEvent,
    ) -> Result<bool, StorageError> {
        let mut state = self.state();
        let Some(index) = state
            .filters
            .iter()
            .position(|stored| stored.id() == filter && stored.revision() == expected_revision)
        else {
            return Ok(false);
        };
        state.filters.remove(index);
        state.events.push(event);
        Ok(true)
    }
}

/// A publisher of filter events that tells nobody: they are already stored.
#[derive(Debug, Clone, Copy, Default)]
pub struct SilentFilterEvents;

impl FilterEventPublisher for SilentFilterEvents {
    async fn publish(&self, _event: FilterEvent) -> Result<(), StorageError> {
        Ok(())
    }
}
