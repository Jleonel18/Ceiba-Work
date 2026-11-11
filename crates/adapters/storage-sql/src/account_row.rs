//! How an account is written to and read from a row, shared by both engines.

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{Account, AccountId, PasswordHash, ServerRole, Username};

use ceiba_kernel::Timestamp;

use crate::error::storage_error;

pub(crate) fn server_role_to_text(server_role: ServerRole) -> &'static str {
    match server_role {
        ServerRole::Admin => "admin",
        ServerRole::User => "user",
    }
}

fn server_role_from_text(text: &str) -> Result<ServerRole, StorageError> {
    match text {
        "admin" => Ok(ServerRole::Admin),
        "user" => Ok(ServerRole::User),
        other => Err(storage_error(format!("unknown server role {other:?}"))),
    }
}

/// Rebuilds an account from the values of its row. Stored data that the
/// domain would not accept is reported as a storage error, never ignored.
#[allow(clippy::too_many_arguments)]
pub(crate) fn account_from_columns(
    id: &str,
    username: &str,
    password_hash: String,
    server_role: &str,
    active: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<Account, StorageError> {
    let id = id
        .parse()
        .map_err(|_| storage_error(format!("stored account id {id:?} is not a UUID")))?;
    let username = Username::new(username)
        .map_err(|_| storage_error(format!("stored username {username:?} is not valid")))?;
    Ok(Account::restore(
        AccountId::new(id),
        username,
        PasswordHash::new(password_hash),
        server_role_from_text(server_role)?,
        active,
        created_at,
        updated_at,
    ))
}
