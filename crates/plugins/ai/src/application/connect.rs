use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    AiProvider, ConnectionStore, Core, KeyVault, ProviderError, Standing, StorageError, VaultError,
};
use crate::domain::{
    AccountId, AiConnected, AiDisconnected, ApiKey, Connection, Model, OrganizationId,
};

/// What the key of that organization is sealed for: it does not open in the
/// row of another.
pub(super) fn purpose(organization: OrganizationId) -> String {
    format!("ai/{}", organization.as_id())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectError {
    NotAllowed,
    /// The organization does not use the plugin.
    PluginOff,
    InvalidKey,
    /// The installation has no key to seal this one with.
    NoVaultKey,
    /// The key stored does not open: it must be written again.
    KeyUnreadable,
    Provider(ProviderError),
    Storage(StorageError),
}

impl From<StorageError> for ConnectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Connects an organization with the provider (E14-2). Connecting it again
/// changes the provider, the key or the model.
pub struct ConnectAi<'a, S, K, P, V, C, G> {
    pub connections: &'a S,
    pub core: &'a K,
    pub provider: &'a P,
    pub vault: &'a V,
    pub clock: &'a C,
    pub ids: &'a G,
}

impl<S, K, P, V, C, G> ConnectAi<'_, S, K, P, V, C, G>
where
    S: ConnectionStore,
    K: Core,
    P: AiProvider,
    V: KeyVault,
    C: Clock,
    G: IdGenerator,
{
    /// Without a `key`, the one already stored stays: it only works for the
    /// provider it is of, and goes to no other (E14-8).
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        key: Option<&str>,
        model: Model,
    ) -> Result<Connection, ConnectError> {
        if self.core.standing(actor, organization).await? != Standing::Configures {
            return Err(ConnectError::NotAllowed);
        }
        if !self.core.is_chosen(organization).await? {
            return Err(ConnectError::PluginOff);
        }
        if !self.vault.has_key() {
            return Err(ConnectError::NoVaultKey);
        }
        let purpose = purpose(organization);
        let (key, sealed) = match key {
            Some(text) => (ApiKey::new(text).ok_or(ConnectError::InvalidKey)?, None),
            None => {
                let stored = self.connections.find(organization).await?;
                let stored = stored
                    .filter(|stored| stored.model.provider == model.provider)
                    .ok_or(ConnectError::InvalidKey)?;
                let key = self.vault.open(&stored.key, &purpose);
                let key = key.map_err(|_| ConnectError::KeyUnreadable)?;
                (key, Some(stored.key))
            }
        };
        self.provider
            .check(&key, model)
            .await
            .map_err(ConnectError::Provider)?;
        let keeps_key = sealed.is_some();
        let sealed = match sealed {
            Some(sealed) => sealed,
            None => self
                .vault
                .seal(&key, &purpose)
                .map_err(|error| match error {
                    VaultError::NoKey => ConnectError::NoVaultKey,
                    VaultError::Unreadable => ConnectError::Storage(StorageError {
                        message: "the key could not be sealed".to_owned(),
                    }),
                })?,
        };
        let connection = Connection {
            organization_id: organization,
            key: sealed,
            model,
            connected_by: actor,
            connected_at: self.clock.now(),
        };
        let event = AiConnected {
            event_id: self.ids.generate(),
            connection,
        };
        if !self.connections.connect(&event, keeps_key).await? {
            return Err(ConnectError::InvalidKey);
        }
        Ok(event.connection)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisconnectError {
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for DisconnectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Disconnects an organization and deletes its key (E14-2). It does not
/// need the plugin, since what it left can always be removed; nor that it
/// is connected.
pub struct DisconnectAi<'a, S, K, C, G> {
    pub connections: &'a S,
    pub core: &'a K,
    pub clock: &'a C,
    pub ids: &'a G,
}

impl<S, K, C, G> DisconnectAi<'_, S, K, C, G>
where
    S: ConnectionStore,
    K: Core,
    C: Clock,
    G: IdGenerator,
{
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<(), DisconnectError> {
        if self.core.standing(actor, organization).await? != Standing::Configures {
            return Err(DisconnectError::NotAllowed);
        }
        let event = AiDisconnected {
            event_id: self.ids.generate(),
            organization_id: organization,
            account_id: actor,
            occurred_at: self.clock.now(),
        };
        self.connections.disconnect(&event).await?;
        Ok(())
    }
}
