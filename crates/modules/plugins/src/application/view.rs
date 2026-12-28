use super::ports::{PluginAccess, PluginChoiceRepository, PluginPrograms, StorageError};
use super::programs::missing;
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
    /// The plugins chosen whose program is not on the computer (E11-5).
    pub missing: Vec<Plugin>,
}

/// Use case: whoever manages the organization sees which plugins it chose
/// (E11-4), which of them wait for their program, and which of the others
/// keep data of it.
pub struct ViewPlugins<'a, R, A, P> {
    choices: &'a R,
    access: &'a A,
    programs: &'a P,
}

impl<'a, R, A, P> ViewPlugins<'a, R, A, P>
where
    R: PluginChoiceRepository,
    A: PluginAccess,
    P: PluginPrograms,
{
    pub fn new(choices: &'a R, access: &'a A, programs: &'a P) -> Self {
        Self {
            choices,
            access,
            programs,
        }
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
        let mut lacking = Vec::new();
        if let Some(choice) = &choice {
            kept.retain(|plugin| !choice.selection().has(*plugin));
            lacking = missing(self.programs, choice).await;
        }
        Ok(PluginsView {
            choice,
            kept,
            missing: lacking,
        })
    }
}
