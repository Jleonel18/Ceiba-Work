//! How a code to reset a password is read back from a row, shared by both
//! engines.

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{AccountId, PasswordReset, PasswordResetId, SessionTokenHash};
use ceiba_kernel::{Id, Timestamp};

use crate::account_row::credential_version_from_column;
use crate::error::storage_error;

fn id(text: &str, what: &str) -> Result<Id, StorageError> {
    text.parse()
        .map_err(|_| storage_error(format!("stored {what} {text:?} is not a UUID")))
}

/// Rebuilds a code from the values of its row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn password_reset_from_columns(
    reset_id: &str,
    account_id: &str,
    token_hash: String,
    issued_by: &str,
    credential_version: i64,
    expires_at: Timestamp,
    used_at: Option<Timestamp>,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<PasswordReset, StorageError> {
    Ok(PasswordReset::restore(
        PasswordResetId::new(id(reset_id, "password reset id")?),
        AccountId::new(id(account_id, "account id")?),
        SessionTokenHash::new(token_hash),
        AccountId::new(id(issued_by, "account id")?),
        credential_version_from_column(credential_version)?,
        created_at,
        expires_at,
        used_at,
        updated_at,
    ))
}
