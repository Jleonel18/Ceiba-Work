use std::sync::Mutex;

use ceiba_kernel::{IdGenerator, Timestamp};

use super::in_memory::yield_now;
use crate::application::ports::{KnownDeviceRepository, StorageError};
use crate::domain::{
    AccountId, AttemptDecision, IdentityEvent, KnownDevice, KnownDeviceId, LoginThrottlePolicy,
    SessionTokenHash,
};

#[derive(Debug, Default)]
struct State {
    devices: Vec<KnownDevice>,
    events: Vec<IdentityEvent>,
}

impl State {
    /// Stores the events, or none of them if any identifier is repeated.
    fn append(&mut self, events: &[IdentityEvent]) -> Result<(), StorageError> {
        for (index, event) in events.iter().enumerate() {
            let repeated = self.events.iter().any(|e| e.id() == event.id())
                || events[..index].iter().any(|e| e.id() == event.id());
            if repeated {
                return Err(StorageError {
                    message: format!("event {} is already stored", event.id()),
                });
            }
        }
        self.events.extend_from_slice(events);
        Ok(())
    }

    /// Deletes the listed devices and stores an event for each one.
    fn forget<G: IdGenerator>(
        &mut self,
        forgotten: &[KnownDeviceId],
        now: Timestamp,
        ids: &G,
    ) -> Vec<IdentityEvent> {
        let events: Vec<IdentityEvent> = self
            .devices
            .iter()
            .filter(|d| forgotten.contains(&d.id()))
            .map(|d| d.forget(ids.generate(), now))
            .collect();
        self.devices.retain(|d| !forgotten.contains(&d.id()));
        // Fresh identifiers: a repeated one is a broken generator.
        self.events.extend_from_slice(&events);
        events
    }
}

/// Keeps known devices and their events in memory instead of a database.
///
/// Every operation holds the one lock from the read to the store, with no
/// await in between, so it is atomic as the port asks.
#[derive(Debug, Default)]
pub struct InMemoryKnownDeviceRepository {
    state: Mutex<State>,
}

impl InMemoryKnownDeviceRepository {
    /// Every event stored so far, in order.
    pub fn stored_events(&self) -> Vec<IdentityEvent> {
        self.state.lock().unwrap().events.clone()
    }
}

impl KnownDeviceRepository for InMemoryKnownDeviceRepository {
    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<KnownDevice>, StorageError> {
        // As a real database call would, so scenarios can catch races.
        yield_now().await;
        let state = self.state.lock().unwrap();
        Ok(state
            .devices
            .iter()
            .find(|d| d.token_hash() == token_hash)
            .cloned())
    }

    async fn register_attempt(
        &self,
        device_id: KnownDeviceId,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<Option<AttemptDecision>, StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        let device = state.devices.iter_mut().find(|d| d.id() == device_id);
        Ok(device.map(|device| device.register_attempt(now, policy)))
    }

    async fn save_new<G: IdGenerator + Sync>(
        &self,
        device: &KnownDevice,
        events: &[IdentityEvent],
        ids: &G,
    ) -> Result<Vec<IdentityEvent>, StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        let taken = state
            .devices
            .iter()
            .any(|d| d.id() == device.id() || d.token_hash() == device.token_hash());
        if taken {
            return Err(StorageError {
                message: "another device has the same identifier or token hash".to_owned(),
            });
        }
        state.append(events)?;
        state.devices.push(device.clone());
        let of_account: Vec<KnownDevice> = state
            .devices
            .iter()
            .filter(|d| d.account_id() == device.account_id())
            .cloned()
            .collect();
        let beyond = KnownDevice::beyond_the_maximum(&of_account);
        Ok(state.forget(&beyond, device.created_at(), ids))
    }

    async fn mark_used(
        &self,
        device_id: KnownDeviceId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        if let Some(device) = state.devices.iter_mut().find(|d| d.id() == device_id) {
            device.used_at(now);
        }
        Ok(())
    }

    async fn forget_all_of<G: IdGenerator + Sync>(
        &self,
        account_id: AccountId,
        except: Option<KnownDeviceId>,
        now: Timestamp,
        ids: &G,
    ) -> Result<Vec<IdentityEvent>, StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        let forgotten: Vec<KnownDeviceId> = state
            .devices
            .iter()
            .filter(|d| d.account_id() == account_id && Some(d.id()) != except)
            .map(KnownDevice::id)
            .collect();
        Ok(state.forget(&forgotten, now, ids))
    }

    async fn list_of(&self, account_id: AccountId) -> Result<Vec<KnownDevice>, StorageError> {
        yield_now().await;
        let state = self.state.lock().unwrap();
        Ok(state
            .devices
            .iter()
            .filter(|d| d.account_id() == account_id)
            .cloned()
            .collect())
    }

    async fn forget_unused(&self, now: Timestamp) -> Result<(), StorageError> {
        yield_now().await;
        self.state
            .lock()
            .unwrap()
            .devices
            .retain(|d| d.is_valid_at(now));
        Ok(())
    }
}
