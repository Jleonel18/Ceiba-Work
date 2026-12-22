use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::application::ports::{PluginChoiceRepository, SaveOutcome, StorageError};
use crate::domain::{OrganizationId, PluginChoice, PluginsChosen};

#[derive(Debug, Default)]
struct State {
    choices: HashMap<OrganizationId, PluginChoice>,
    events: Vec<PluginsChosen>,
}

/// Choices kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPluginChoiceRepository {
    state: Arc<Mutex<State>>,
}

impl InMemoryPluginChoiceRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every event stored, in order.
    pub fn stored_events(&self) -> Vec<PluginsChosen> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.events.clone()
    }
}

impl PluginChoiceRepository for InMemoryPluginChoiceRepository {
    async fn find(
        &self,
        organization: OrganizationId,
    ) -> Result<Option<PluginChoice>, StorageError> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(state.choices.get(&organization).cloned())
    }

    async fn save(
        &self,
        choice: &PluginChoice,
        event: &PluginsChosen,
    ) -> Result<SaveOutcome, StorageError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let stored = state
            .choices
            .get(&choice.organization_id())
            .map_or(0, PluginChoice::revision);
        if stored.checked_add(1) != Some(choice.revision()) {
            return Ok(SaveOutcome::Stale);
        }
        state
            .choices
            .insert(choice.organization_id(), choice.clone());
        state.events.push(event.clone());
        Ok(SaveOutcome::Saved)
    }
}
