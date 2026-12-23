use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ceiba_kernel::Timestamp;

use crate::application::ports::{RepositoryStore, StorageError, SyncResult};
use crate::domain::{
    Link, LinkKey, ProjectId, Repository, RepositoryConnected, RepositoryDisconnected,
    RepositoryId, RepositoryName,
};

#[derive(Debug, Clone)]
struct Stored {
    repository: Repository,
    next_sync_at: Timestamp,
    links: BTreeMap<LinkKey, Link>,
}

#[derive(Debug, Default)]
struct State {
    stored: Vec<Stored>,
    connected: Vec<RepositoryConnected>,
    disconnected: Vec<RepositoryDisconnected>,
}

/// Repositories kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryRepositoryStore {
    state: Arc<Mutex<State>>,
}

impl InMemoryRepositoryStore {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_empty(&self) -> bool {
        self.state().stored.is_empty()
    }

    pub fn connected(&self) -> Vec<RepositoryConnected> {
        self.state().connected.clone()
    }

    pub fn disconnected(&self) -> Vec<RepositoryDisconnected> {
        self.state().disconnected.clone()
    }
}

impl RepositoryStore for InMemoryRepositoryStore {
    async fn connect(&self, event: &RepositoryConnected) -> Result<Repository, StorageError> {
        let mut state = self.state();
        state.connected.push(event.clone());
        let new = &event.repository;
        let known = state.stored.iter_mut().find(|known| {
            known.repository.project_id == new.project_id && known.repository.name == new.name
        });
        if let Some(known) = known {
            known.repository = Repository {
                id: known.repository.id,
                synced_at: known.repository.synced_at,
                ..new.clone()
            };
            known.next_sync_at = event.occurred_at;
            return Ok(known.repository.clone());
        }
        state.stored.push(Stored {
            repository: new.clone(),
            next_sync_at: event.occurred_at,
            links: BTreeMap::new(),
        });
        Ok(new.clone())
    }

    async fn disconnect(&self, event: &RepositoryDisconnected) -> Result<bool, StorageError> {
        let mut state = self.state();
        let before = state.stored.len();
        state
            .stored
            .retain(|known| known.repository.id != event.repository.id);
        let removed = state.stored.len() < before;
        if removed {
            state.disconnected.push(event.clone());
        }
        Ok(removed)
    }

    async fn forget(&self, id: RepositoryId) -> Result<(), StorageError> {
        self.state()
            .stored
            .retain(|known| known.repository.id != id);
        Ok(())
    }

    async fn of_project(&self, project: ProjectId) -> Result<Vec<Repository>, StorageError> {
        let mut found: Vec<_> = self
            .state()
            .stored
            .iter()
            .filter(|known| known.repository.project_id == project)
            .map(|known| known.repository.clone())
            .collect();
        found.sort_by_key(|repository| repository.name.canonical());
        Ok(found)
    }

    async fn take_due(
        &self,
        now: Timestamp,
        until: Timestamp,
    ) -> Result<Option<Repository>, StorageError> {
        let mut state = self.state();
        let due = state
            .stored
            .iter_mut()
            .filter(|known| known.next_sync_at <= now)
            .min_by_key(|known| known.next_sync_at);
        Ok(due.map(|known| {
            known.next_sync_at = until;
            known.repository.clone()
        }))
    }

    async fn take(
        &self,
        id: RepositoryId,
        until: Timestamp,
    ) -> Result<Option<Repository>, StorageError> {
        let mut state = self.state();
        let found = state
            .stored
            .iter_mut()
            .find(|known| known.repository.id == id);
        Ok(found.map(|known| {
            known.next_sync_at = until;
            known.repository.clone()
        }))
    }

    async fn links(&self, id: RepositoryId) -> Result<Vec<Link>, StorageError> {
        let state = self.state();
        let found = state.stored.iter().find(|known| known.repository.id == id);
        Ok(found
            .map(|known| known.links.values().cloned().collect())
            .unwrap_or_default())
    }

    async fn finish_sync(
        &self,
        repository: &Repository,
        result: &SyncResult,
    ) -> Result<bool, StorageError> {
        let mut state = self.state();
        let Some(known) = state.stored.iter_mut().find(|known| {
            known.repository.id == repository.id && known.repository.token == repository.token
        }) else {
            return Ok(false);
        };
        known.repository.synced_at = result.synced_at.or(known.repository.synced_at);
        known.repository.problem = result.problem;
        known.next_sync_at = result.next_sync_at;
        for key in &result.gone {
            known.links.remove(key);
        }
        for link in &result.changed {
            known.links.insert(link.key(), link.clone());
        }
        Ok(true)
    }

    async fn links_of_issue(
        &self,
        project: ProjectId,
        issue_number: u32,
    ) -> Result<Vec<(RepositoryName, Link)>, StorageError> {
        let state = self.state();
        Ok(state
            .stored
            .iter()
            .filter(|known| known.repository.project_id == project)
            .flat_map(|known| {
                known
                    .links
                    .values()
                    .filter(|link| link.issue_number == issue_number)
                    .map(|link| (known.repository.name.clone(), link.clone()))
            })
            .collect())
    }
}
