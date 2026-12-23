use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{EraseOutcome, PluginAccess, PluginChoiceRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, Plugin, PluginDataErased};

/// Why the data of a plugin was not erased.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErasePluginDataError {
    NotAllowed,
    /// The organization uses it: it is turned off first.
    InUse,
    Storage(StorageError),
}

impl From<StorageError> for ErasePluginDataError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: whoever manages the organization erases what a plugin it no
/// longer uses had stored for it (E11-2, D79). Nothing to erase is no
/// failure.
pub struct ErasePluginData<'a, R, A, C, G> {
    choices: &'a R,
    access: &'a A,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, C, G> ErasePluginData<'a, R, A, C, G>
where
    R: PluginChoiceRepository,
    A: PluginAccess,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(choices: &'a R, access: &'a A, clock: &'a C, ids: &'a G) -> Self {
        Self {
            choices,
            access,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        plugin: Plugin,
    ) -> Result<(), ErasePluginDataError> {
        if !self.access.may_manage_plugins(actor, organization).await? {
            return Err(ErasePluginDataError::NotAllowed);
        }
        let event = PluginDataErased {
            event_id: self.ids.generate(),
            organization_id: organization,
            plugin,
            account_id: actor,
            occurred_at: self.clock.now(),
        };
        match self.choices.erase_data(&event).await? {
            EraseOutcome::Erased | EraseOutcome::Nothing => Ok(()),
            EraseOutcome::InUse => Err(ErasePluginDataError::InUse),
        }
    }
}
