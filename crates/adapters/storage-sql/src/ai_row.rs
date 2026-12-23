//! How the connection of an organization with a provider of artificial
//! intelligence is read from its row, shared by both engines (E14-2).

use ceiba_ai::application::ports::StorageError;
use ceiba_ai::domain::{AccountId, Connection, ModelTier, OrganizationId, SealedKey};
use ceiba_kernel::Timestamp;

use crate::error::ai_storage_error;

pub(crate) fn connection_from_columns(
    organization_id: OrganizationId,
    key: String,
    model: &str,
    connected_by: &str,
    connected_at: Timestamp,
) -> Result<Connection, StorageError> {
    let invalid = |what, text| ai_storage_error(format!("stored {what} {text:?} is not valid"));
    Ok(Connection {
        organization_id,
        key: SealedKey::from_text(key),
        model: ModelTier::from_id(model).ok_or_else(|| invalid("model", model))?,
        connected_by: AccountId::new(
            connected_by
                .parse()
                .map_err(|_| invalid("identifier", connected_by))?,
        ),
        connected_at,
    })
}
