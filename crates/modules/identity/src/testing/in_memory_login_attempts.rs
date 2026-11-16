use std::collections::HashMap;
use std::sync::Mutex;

use ceiba_kernel::Timestamp;

use super::in_memory::yield_now;
use crate::application::ports::{LoginAttemptRepository, StorageError};
use crate::domain::{AttemptDecision, LoginAttempts, LoginThrottlePolicy, Username};

/// Keeps the login attempts of each username in memory instead of a
/// database.
///
/// Every operation holds the one lock from the read to the store, with no
/// await in between, so it is atomic as the port asks.
#[derive(Debug, Default)]
pub struct InMemoryLoginAttemptRepository {
    records: Mutex<HashMap<Username, LoginAttempts>>,
}

impl InMemoryLoginAttemptRepository {
    /// How many records are stored.
    pub fn stored_count(&self) -> usize {
        self.records.lock().unwrap().len()
    }
}

impl LoginAttemptRepository for InMemoryLoginAttemptRepository {
    async fn register_attempt(
        &self,
        username: &Username,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<AttemptDecision, StorageError> {
        // As a real database call would, so scenarios can catch races.
        yield_now().await;
        let mut records = self.records.lock().unwrap();
        let (decision, record) =
            LoginAttempts::register(records.get(username), username, now, policy);
        if let Some(record) = record {
            records.insert(username.clone(), record);
        }
        Ok(decision)
    }

    async fn clear(&self, username: &Username) -> Result<(), StorageError> {
        yield_now().await;
        self.records.lock().unwrap().remove(username);
        Ok(())
    }

    async fn forget_idle(
        &self,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<(), StorageError> {
        yield_now().await;
        self.records
            .lock()
            .unwrap()
            .retain(|_, record| !record.is_idle(now, policy));
        Ok(())
    }

    async fn find(&self, username: &Username) -> Result<Option<LoginAttempts>, StorageError> {
        Ok(self.records.lock().unwrap().get(username).cloned())
    }
}
