use std::sync::{Arc, Mutex, MutexGuard};

use crate::application::ports::{SavedVersion, StorageError, VersionRepository};
use crate::domain::{ProjectId, Version, VersionEvent, VersionId};

#[derive(Debug, Default)]
struct State {
    versions: Vec<Version>,
    events: Vec<VersionEvent>,
}

/// Version repository kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryVersionRepository {
    state: Arc<Mutex<State>>,
}

impl InMemoryVersionRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Every event stored with a version, in storage order.
    pub fn stored_events(&self) -> Vec<VersionEvent> {
        self.state().events.clone()
    }
}

fn name_taken(versions: &[Version], version: &Version) -> bool {
    versions.iter().any(|stored| {
        stored.id() != version.id()
            && stored.project_id() == version.project_id()
            && stored.name().key() == version.name().key()
    })
}

impl VersionRepository for InMemoryVersionRepository {
    async fn create(
        &self,
        version: Version,
        event: VersionEvent,
    ) -> Result<SavedVersion, StorageError> {
        let mut state = self.state();
        if name_taken(&state.versions, &version) {
            return Ok(SavedVersion::NameTaken);
        }
        state.versions.push(version.clone());
        state.events.push(event);
        Ok(SavedVersion::Saved(Box::new(version)))
    }

    async fn find(&self, version: VersionId) -> Result<Option<Version>, StorageError> {
        Ok(self
            .state()
            .versions
            .iter()
            .find(|stored| stored.id() == version)
            .cloned())
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Version>, StorageError> {
        let mut versions: Vec<_> = self
            .state()
            .versions
            .iter()
            .filter(|version| version.project_id() == project)
            .cloned()
            .collect();
        versions.sort_by_key(|version| (version.created_at(), version.id()));
        Ok(versions)
    }

    async fn save(
        &self,
        version: Version,
        expected_revision: u64,
        event: VersionEvent,
    ) -> Result<SavedVersion, StorageError> {
        let mut state = self.state();
        // As the guarded update of the SQL adapters: an old revision matches
        // no row, before the unique name is ever checked.
        let Some(index) = state.versions.iter().position(|stored| {
            stored.id() == version.id() && stored.revision() == expected_revision
        }) else {
            return Ok(SavedVersion::ChangedMeanwhile);
        };
        if name_taken(&state.versions, &version) {
            return Ok(SavedVersion::NameTaken);
        }
        state.versions[index] = version.clone();
        state.events.push(event);
        Ok(SavedVersion::Saved(Box::new(version)))
    }
}
