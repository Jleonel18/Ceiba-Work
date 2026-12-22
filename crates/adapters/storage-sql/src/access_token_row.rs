//! How a personal token is read back from a row, shared by both engines.

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{
    AccessLevel, AccessToken, AccessTokenId, AccessTokenName, AccountId, OrganizationId,
    SessionTokenHash,
};
use ceiba_kernel::{Id, Timestamp};

use crate::account_row::credential_version_from_column;
use crate::error::storage_error;

/// The columns of a row as text and numbers, whatever the engine.
pub(crate) struct AccessTokenColumns {
    pub(crate) id: String,
    pub(crate) account_id: String,
    pub(crate) organization_id: String,
    pub(crate) name: String,
    pub(crate) access: String,
    pub(crate) token_hash: String,
    pub(crate) credential_version: i64,
    pub(crate) created_at: Timestamp,
    pub(crate) expires_at: Timestamp,
    pub(crate) revoked_at: Option<Timestamp>,
}

fn id(text: &str, what: &str) -> Result<Id, StorageError> {
    text.parse()
        .map_err(|_| storage_error(format!("stored {what} {text:?} is not a UUID")))
}

impl TryFrom<AccessTokenColumns> for AccessToken {
    type Error = StorageError;

    fn try_from(row: AccessTokenColumns) -> Result<Self, StorageError> {
        let name = AccessTokenName::new(&row.name)
            .map_err(|_| storage_error("a stored access token has a name that is not valid"))?;
        let access = AccessLevel::from_id(&row.access)
            .ok_or_else(|| storage_error(format!("unknown stored access {:?}", row.access)))?;
        Ok(Self::restore(
            AccessTokenId::new(id(&row.id, "access token id")?),
            AccountId::new(id(&row.account_id, "account id")?),
            OrganizationId::new(id(&row.organization_id, "organization id")?),
            name,
            access,
            SessionTokenHash::new(row.token_hash),
            credential_version_from_column(row.credential_version)?,
            row.created_at,
            row.expires_at,
            row.revoked_at,
        ))
    }
}
