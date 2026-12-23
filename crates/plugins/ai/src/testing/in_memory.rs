use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::application::ports::{ConnectionStore, StorageError};
use crate::domain::{AiConnected, AiDisconnected, Connection, OrganizationId};

#[derive(Debug, Default)]
struct State {
    connections: BTreeMap<OrganizationId, Connection>,
    events: Vec<&'static str>,
}

/// Connections kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryConnectionStore {
    state: Arc<Mutex<State>>,
}

impl InMemoryConnectionStore {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The names of the events stored, in order.
    pub fn events(&self) -> Vec<&'static str> {
        self.state().events.clone()
    }
}

impl ConnectionStore for InMemoryConnectionStore {
    async fn find(&self, organization: OrganizationId) -> Result<Option<Connection>, StorageError> {
        Ok(self.state().connections.get(&organization).cloned())
    }

    async fn connect(&self, event: &AiConnected, keeps_key: bool) -> Result<bool, StorageError> {
        let mut state = self.state();
        let connection = event.connection.clone();
        let known = state.connections.get(&connection.organization_id);
        let kept = known.is_some_and(|known| {
            known.key == connection.key && known.model.provider == connection.model.provider
        });
        if keeps_key && !kept {
            return Ok(false);
        }
        state
            .connections
            .insert(connection.organization_id, connection);
        state.events.push(AiConnected::NAME);
        Ok(true)
    }

    async fn disconnect(&self, event: &AiDisconnected) -> Result<bool, StorageError> {
        let mut state = self.state();
        let removed = state.connections.remove(&event.organization_id).is_some();
        if removed {
            state.events.push(AiDisconnected::NAME);
        }
        Ok(removed)
    }
}
