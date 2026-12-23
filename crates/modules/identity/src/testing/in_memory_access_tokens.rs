use std::sync::Mutex;

use super::in_memory::yield_now;
use crate::application::ports::{AccessTokenRepository, StorageError};
use crate::domain::{
    AccessToken, AccessTokenId, AccountId, IdentityEvent, OrganizationId, SessionTokenHash,
};
use ceiba_kernel::Timestamp;

/// Keeps personal tokens and their events in memory instead of a database.
#[derive(Debug, Default)]
pub struct InMemoryAccessTokenRepository {
    // One lock for both, so a token and its event change together.
    state: Mutex<(Vec<AccessToken>, Vec<IdentityEvent>)>,
}

impl InMemoryAccessTokenRepository {
    /// Every event stored so far, in order.
    pub fn stored_events(&self) -> Vec<IdentityEvent> {
        self.state.lock().unwrap().1.clone()
    }

    fn find(&self, wanted: impl Fn(&AccessToken) -> bool) -> Vec<AccessToken> {
        let state = self.state.lock().unwrap();
        state
            .0
            .iter()
            .filter(|token| wanted(token))
            .cloned()
            .collect()
    }
}

impl AccessTokenRepository for InMemoryAccessTokenRepository {
    async fn find_by_id(&self, id: AccessTokenId) -> Result<Option<AccessToken>, StorageError> {
        yield_now().await;
        Ok(self.find(|token| token.id() == id).pop())
    }

    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<AccessToken>, StorageError> {
        Ok(self.find(|token| token.token_hash() == token_hash).pop())
    }

    async fn list(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<Vec<AccessToken>, StorageError> {
        Ok(self
            .find(|token| token.account_id() == account && token.organization_id() == organization))
    }

    async fn add(&self, token: &AccessToken, event: &IdentityEvent) -> Result<(), StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        if state
            .0
            .iter()
            .any(|other| other.id() == token.id() || other.token_hash() == token.token_hash())
        {
            return Err(StorageError {
                message: "another token has the same id or hash".to_owned(),
            });
        }
        state.0.push(token.clone());
        state.1.push(event.clone());
        Ok(())
    }

    async fn revoke(
        &self,
        token: &AccessToken,
        event: &IdentityEvent,
    ) -> Result<bool, StorageError> {
        yield_now().await;
        let mut state = self.state.lock().unwrap();
        let Some(stored) = state
            .0
            .iter_mut()
            .find(|stored| stored.id() == token.id() && stored.revoked_at().is_none())
        else {
            return Ok(false);
        };
        *stored = token.clone();
        state.1.push(event.clone());
        Ok(true)
    }

    async fn forget_ended(&self, now: Timestamp) -> Result<(), StorageError> {
        let mut state = self.state.lock().unwrap();
        state.0.retain(|token| !token.is_forgettable(now));
        Ok(())
    }
}
