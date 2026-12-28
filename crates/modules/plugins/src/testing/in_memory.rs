use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use crate::application::ports::{
    EraseOutcome, PluginChoiceRepository, SaveOutcome, StorageError, TurnOutcome,
};
use crate::domain::{
    InstalledPlugins, OrganizationId, Plugin, PluginChoice, PluginDataErased, PluginsChosen,
    ProjectId, ProjectPluginTurned,
};

#[derive(Debug, Default)]
struct State {
    choices: HashMap<OrganizationId, PluginChoice>,
    events: Vec<PluginsChosen>,
    data: HashMap<OrganizationId, BTreeSet<Plugin>>,
    erased: Vec<PluginDataErased>,
    off: BTreeSet<(ProjectId, Plugin)>,
    turned: Vec<ProjectPluginTurned>,
}

/// Choices kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPluginChoiceRepository {
    installed: InstalledPlugins,
    state: Arc<Mutex<State>>,
}

impl InMemoryPluginChoiceRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// The same storage, on an installation with only those plugins.
    #[must_use]
    pub fn on(&self, installed: InstalledPlugins) -> Self {
        Self {
            installed,
            state: Arc::clone(&self.state),
        }
    }

    /// As if the plugin had stored something for the organization.
    pub fn store_data(&self, organization: OrganizationId, plugin: Plugin) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.data.entry(organization).or_default().insert(plugin);
    }

    /// What was turned on and off in the projects, in order.
    pub fn turned_events(&self) -> Vec<ProjectPluginTurned> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.turned.clone()
    }

    /// The data erased, in order.
    pub fn erased_events(&self) -> Vec<PluginDataErased> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.erased.clone()
    }

    /// Every event stored, in order.
    pub fn stored_events(&self) -> Vec<PluginsChosen> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.events.clone()
    }
}

impl PluginChoiceRepository for InMemoryPluginChoiceRepository {
    fn installed(&self) -> &InstalledPlugins {
        &self.installed
    }

    async fn find(
        &self,
        organization: OrganizationId,
    ) -> Result<Option<PluginChoice>, StorageError> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let choice = state.choices.get(&organization).cloned();
        Ok(choice.map(|choice| choice.on(&self.installed)))
    }

    async fn chosen_by_someone(&self) -> Result<Vec<Plugin>, StorageError> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let chosen: BTreeSet<_> = state
            .choices
            .values()
            .flat_map(|choice| choice.selection().plugins())
            .filter(|plugin| self.installed.has(*plugin))
            .collect();
        Ok(chosen.into_iter().collect())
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

    async fn with_data(&self, organization: OrganizationId) -> Result<Vec<Plugin>, StorageError> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let data = state.data.get(&organization);
        Ok(data.into_iter().flatten().copied().collect())
    }

    async fn erase_data(&self, event: &PluginDataErased) -> Result<EraseOutcome, StorageError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let in_use = state
            .choices
            .get(&event.organization_id)
            .is_some_and(|choice| choice.selection().has(event.plugin));
        if in_use && self.installed.has(event.plugin) {
            return Ok(EraseOutcome::InUse);
        }
        let erased = state
            .data
            .get_mut(&event.organization_id)
            .is_some_and(|data| data.remove(&event.plugin));
        if !erased {
            return Ok(EraseOutcome::Nothing);
        }
        state.erased.push(event.clone());
        Ok(EraseOutcome::Erased)
    }

    async fn off_in(&self, project: ProjectId) -> Result<Vec<Plugin>, StorageError> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let of_project = state.off.iter().filter(|(of, _)| *of == project);
        Ok(of_project.map(|(_, plugin)| *plugin).collect())
    }

    /// It knows no projects, so none is gone.
    async fn turn(&self, event: &ProjectPluginTurned) -> Result<TurnOutcome, StorageError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let place = (event.project_id, event.plugin);
        let changed = if event.on {
            state.off.remove(&place)
        } else {
            state.off.insert(place)
        };
        if !changed {
            return Ok(TurnOutcome::Unchanged);
        }
        state.turned.push(event.clone());
        Ok(TurnOutcome::Turned)
    }
}
