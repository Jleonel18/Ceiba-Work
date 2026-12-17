use std::sync::{Mutex, PoisonError};

use crate::{StorageHealth, StorageUnavailable};

/// A controllable storage health check for tests.
#[derive(Debug, Default)]
pub struct InMemoryStorageHealth {
    failure: Mutex<Option<String>>,
}

impl InMemoryStorageHealth {
    /// Makes the next and subsequent checks report this failure.
    pub fn fail(&self, message: impl Into<String>) {
        *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(message.into());
    }

    /// Makes subsequent checks succeed.
    pub fn recover(&self) {
        *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl StorageHealth for InMemoryStorageHealth {
    async fn check(&self) -> Result<(), StorageUnavailable> {
        let failure = self
            .failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        failure.map_or(Ok(()), |message| Err(StorageUnavailable { message }))
    }
}

#[cfg(test)]
mod tests {
    use super::InMemoryStorageHealth;
    use crate::{StorageHealth, StorageUnavailable};

    #[test]
    fn answers_and_recovers() {
        futures::executor::block_on(async {
            let health = InMemoryStorageHealth::default();
            assert_eq!(health.check().await, Ok(()));

            health.fail("offline");
            assert_eq!(
                health.check().await,
                Err(StorageUnavailable {
                    message: "offline".to_owned()
                })
            );

            health.recover();
            assert_eq!(health.check().await, Ok(()));
        });
    }
}
