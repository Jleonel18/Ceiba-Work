//! Output ports of the plugins module.

use std::future::Future;

use crate::domain::{AccountId, OrganizationId, PluginChoice, PluginsChosen};

/// Failure of the storage behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What happened when trying to save a choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    /// The stored choice is not the one just before this: nothing was saved.
    Stale,
}

/// Persistence of the choice of each organization.
pub trait PluginChoiceRepository {
    fn find(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Option<PluginChoice>, StorageError>> + Send;

    /// Saves the choice and its event in one transaction. Only the revision
    /// after the stored one is saved, 1 if there is none; checking and
    /// saving are one atomic operation.
    fn save(
        &self,
        choice: &PluginChoice,
        event: &PluginsChosen,
    ) -> impl Future<Output = Result<SaveOutcome, StorageError>> + Send;
}

/// Who may see and choose the plugins of an organization. The composition
/// root answers it with the identity module.
pub trait PluginAccess {
    fn may_manage_plugins(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}
