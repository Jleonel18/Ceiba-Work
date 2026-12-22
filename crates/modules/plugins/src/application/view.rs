use super::ports::{PluginAccess, PluginChoiceRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, PluginChoice};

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

/// Use case: whoever manages the organization sees which plugins it chose
/// (E11-4); none yet if it never did.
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
    ) -> Result<Option<PluginChoice>, ViewPluginsError> {
        if !self.access.may_manage_plugins(actor, organization).await? {
            return Err(ViewPluginsError::NotAllowed);
        }
        Ok(self.choices.find(organization).await?)
    }
}
