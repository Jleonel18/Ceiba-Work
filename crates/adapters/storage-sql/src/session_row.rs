//! How a session is read back from a row, shared by both engines.

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{AccountId, DeviceName, Session, SessionId, SessionTokenHash};
use ceiba_kernel::{Id, Timestamp};

use crate::error::storage_error;

fn id(text: &str, what: &str) -> Result<Id, StorageError> {
    text.parse()
        .map_err(|_| storage_error(format!("stored {what} {text:?} is not a UUID")))
}

/// Rebuilds a session from the values of its row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn session_from_columns(
    session_id: &str,
    account_id: &str,
    token_hash: String,
    device: Option<String>,
    expires_at: Timestamp,
    revoked_at: Option<Timestamp>,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<Session, StorageError> {
    Ok(Session::restore(
        SessionId::new(id(session_id, "session id")?),
        AccountId::new(id(account_id, "account id")?),
        SessionTokenHash::new(token_hash),
        device.as_deref().and_then(DeviceName::new),
        created_at,
        expires_at,
        revoked_at,
        updated_at,
    ))
}
