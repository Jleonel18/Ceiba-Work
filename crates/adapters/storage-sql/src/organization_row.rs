//! How organizations and their members are written to and read from rows,
//! shared by both engines.

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{
    Account, AccountId, Organization, OrganizationId, OrganizationMember, OrganizationName,
    OrganizationRole, TeamCode,
};
use ceiba_kernel::Timestamp;

use crate::error::storage_error;

pub(crate) fn role_to_text(role: OrganizationRole) -> &'static str {
    match role {
        OrganizationRole::Owner => "owner",
        OrganizationRole::Admin => "admin",
        OrganizationRole::Member => "member",
    }
}

pub(crate) fn role_from_text(text: &str) -> Result<OrganizationRole, StorageError> {
    match text {
        "owner" => Ok(OrganizationRole::Owner),
        "admin" => Ok(OrganizationRole::Admin),
        "member" => Ok(OrganizationRole::Member),
        other => Err(storage_error(format!(
            "unknown organization role {other:?}"
        ))),
    }
}

fn id_from_text(id: &str, what: &str) -> Result<ceiba_kernel::Id, StorageError> {
    id.parse()
        .map_err(|_| storage_error(format!("stored {what} id {id:?} is not a UUID")))
}

fn revision_from_column(revision: i64) -> Result<u32, StorageError> {
    u32::try_from(revision)
        .ok()
        .filter(|revision| *revision >= 1)
        .ok_or_else(|| storage_error(format!("stored revision {revision} is not valid")))
}

/// Rebuilds an organization from the values of its row. Stored data that the
/// domain would not accept is reported as a storage error, never ignored.
pub(crate) fn organization_from_columns(
    id: &str,
    name: &str,
    team_code: &str,
    revision: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<Organization, StorageError> {
    let name = OrganizationName::new(name)
        .map_err(|_| storage_error(format!("stored organization name {name:?} is not valid")))?;
    let team_code =
        TeamCode::parse(team_code).map_err(|_| storage_error("stored team code is not valid"))?;
    Ok(Organization::restore(
        OrganizationId::new(id_from_text(id, "organization")?),
        name,
        team_code,
        revision_from_column(revision)?,
        created_at,
        updated_at,
    ))
}

/// Rebuilds a member from the values of its row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn member_from_columns(
    organization_id: &str,
    account_id: &str,
    role: &str,
    expelled_at: Option<Timestamp>,
    revision: i64,
    admission_revision: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<OrganizationMember, StorageError> {
    Ok(OrganizationMember::restore(
        OrganizationId::new(id_from_text(organization_id, "organization")?),
        AccountId::new(id_from_text(account_id, "account")?),
        role_from_text(role)?,
        expelled_at,
        revision_from_column(revision)?,
        revision_from_column(admission_revision)?,
        created_at,
        updated_at,
    ))
}

/// A membership saved together with a new account must be that account's,
/// in that organization (when one is given): anything else is a mistake of
/// the caller, reported before touching the database.
pub(crate) fn check_belongs(
    account: &Account,
    member: &OrganizationMember,
    organization_id: Option<OrganizationId>,
) -> Result<(), StorageError> {
    let wrong_organization = organization_id.is_some_and(|id| id != member.organization_id());
    if member.account_id() != account.id() || wrong_organization {
        return Err(storage_error(
            "the membership does not belong to the new account",
        ));
    }
    Ok(())
}
