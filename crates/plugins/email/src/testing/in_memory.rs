use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::application::ports::{PreferenceRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, Preference};

type Stored = BTreeMap<(AccountId, OrganizationId), Preference>;

/// The preferences of a test. Its clones share what they store.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPreferenceRepository {
    stored: Arc<Mutex<Stored>>,
}

impl PreferenceRepository for InMemoryPreferenceRepository {
    async fn find(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<Option<Preference>, StorageError> {
        let stored = self.stored.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(stored.get(&(account, organization)).copied())
    }

    async fn save(
        &self,
        account: AccountId,
        organization: OrganizationId,
        preference: Preference,
    ) -> Result<(), StorageError> {
        let mut stored = self.stored.lock().unwrap_or_else(PoisonError::into_inner);
        stored.insert((account, organization), preference);
        Ok(())
    }
}
