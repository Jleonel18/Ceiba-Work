//! How an account is written to and read from a row, shared by both engines.

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{
    Account, AccountId, Email, OrganizationMember, OrganizationRole, PasswordHash, Username,
};

use ceiba_kernel::Timestamp;

use crate::error::storage_error;
use crate::organization_row::role_to_text;

/// Reads a credential version, of an account or of a session, as stored.
pub(crate) fn credential_version_from_column(stored: i64) -> Result<u32, StorageError> {
    u32::try_from(stored)
        .map_err(|_| storage_error(format!("stored credential version {stored} is not valid")))
}

/// Rebuilds an account from the values of its row. Stored data that the
/// domain would not accept is reported as a storage error, never ignored.
#[allow(clippy::too_many_arguments)]
pub(crate) fn account_from_columns(
    id: &str,
    username: &str,
    email: Option<&str>,
    // `None` only for the local account (D63).
    password_hash: Option<String>,
    credential_version: i64,
    active: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<Account, StorageError> {
    let id = id
        .parse()
        .map_err(|_| storage_error(format!("stored account id {id:?} is not a UUID")))?;
    let username = Username::new(username)
        // The value is never written: it would reach the logs (D64).
        .map_err(|_| storage_error(format!("stored username of account {id} is not valid")))?;
    let email = email
        .map(|text| {
            Email::new(text)
                .map_err(|_| storage_error(format!("stored email of account {id} is not valid")))
        })
        .transpose()?;
    Ok(Account::restore(
        AccountId::new(id),
        username,
        email,
        password_hash.map(PasswordHash::new),
        credential_version_from_column(credential_version)?,
        active,
        created_at,
        updated_at,
    ))
}

/// A deactivated or reactivated account is saved with its own memberships
/// (E1-10); one of somebody else is a mistake of the caller.
pub(crate) fn ensure_memberships_of(
    account: &Account,
    memberships: &[OrganizationMember],
) -> Result<(), StorageError> {
    if memberships
        .iter()
        .all(|member| member.account_id() == account.id())
    {
        Ok(())
    } else {
        Err(storage_error("a membership of another account"))
    }
}

/// Whether a one-time code may still set the password of an account whose
/// memberships are now `stored` (organization, role, whether expelled,
/// whether gone) and
/// were `checked` when the code was: nobody else resets an Owner's (D22),
/// and the person must not work now in an organization they did not then
/// (E18-2), nor have left one since (E18-9).
pub(crate) fn may_reset_password(
    stored: &[(String, String, bool, bool)],
    checked: &[OrganizationMember],
) -> bool {
    let owner = role_to_text(OrganizationRole::Owner);
    stored.iter().all(|(organization, role, expelled, left)| {
        let known = checked.iter().any(|member| {
            member.is_present() && member.organization_id().as_id().to_string() == *organization
        });
        let stands = if *left { !known } else { *expelled || known };
        role != owner && stands
    })
}
