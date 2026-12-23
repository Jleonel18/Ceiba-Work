use super::ports::{PluginAccess, PluginChoiceRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, Plugin, PluginChoice};

/// Why the choice was not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewPluginsError {
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ViewPluginsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// What [`ViewPlugins`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginsView {
    /// None yet if the organization never chose.
    pub choice: Option<PluginChoice>,
    /// The plugins it does not use that still have data of it (E11-2).
    pub kept: Vec<Plugin>,
}

/// Use case: whoever manages the organization sees which plugins it chose
/// (E11-4), and which of the others keep data of it.
pub struct ViewPlugins<'a, R, A> {
    choices: &'a R,
    access: &'a A,
}

impl<'a, R: PluginChoiceRepository, A: PluginAccess> ViewPlugins<'a, R, A> {
    pub fn new(choices: &'a R, access: &'a A) -> Self {
        Self { choices, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<PluginsView, ViewPluginsError> {
        if !self.access.may_manage_plugins(actor, organization).await? {
            return Err(ViewPluginsError::NotAllowed);
        }
        let choice = self.choices.find(organization).await?;
        let mut kept = self.choices.with_data(organization).await?;
        if let Some(choice) = &choice {
            kept.retain(|plugin| !choice.selection().has(*plugin));
        }
        Ok(PluginsView { choice, kept })
    }
}
