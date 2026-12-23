use super::ports::{ConnectionStore, Core, KeyVault, Standing, StorageError};
use crate::domain::{AccountId, ModelTier, OrganizationId};

/// The AI of an organization, for one of its members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiView {
    /// The organization does not use the plugin.
    Off,
    On {
        /// The model that answers, if it is connected.
        model: Option<ModelTier>,
        /// Whether the person connects and disconnects it.
        may_configure: bool,
        /// Whether the installation has a key to seal the provider's with:
        /// without it nothing can be connected.
        can_connect: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewError {
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ViewError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Says whether an organization is connected, never its key (E14-2).
pub struct ViewAi<'a, S, K, V> {
    pub connections: &'a S,
    pub core: &'a K,
    pub vault: &'a V,
}

impl<S: ConnectionStore, K: Core, V: KeyVault> ViewAi<'_, S, K, V> {
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<AiView, ViewError> {
        let standing = self.core.standing(actor, organization).await?;
        if standing == Standing::None {
            return Err(ViewError::NotAllowed);
        }
        if !self.core.is_chosen(organization).await? {
            return Ok(AiView::Off);
        }
        let connection = self.connections.find(organization).await?;
        Ok(AiView::On {
            model: connection.map(|connection| connection.model),
            may_configure: standing == Standing::Configures,
            can_connect: self.vault.has_key(),
        })
    }
}
