//! How organizations and their members are written to and read from rows,
//! shared by both engines.

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{
    Absence, Account, AccountId, Organization, OrganizationId, OrganizationMember,
    OrganizationName, OrganizationRole, OwnershipTransfer, OwnershipTransferId, TeamCode,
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

/// Why a member is not in its organization, from its two columns: at most one
/// of them has a value.
pub(crate) fn absence_from_columns(
    expelled_at: Option<Timestamp>,
    left_at: Option<Timestamp>,
) -> Result<Option<Absence>, StorageError> {
    match (expelled_at, left_at) {
        (None, None) => Ok(None),
        (Some(since), None) => Ok(Some(Absence::Expelled { since })),
        (None, Some(since)) => Ok(Some(Absence::Left { since })),
        (Some(_), Some(_)) => Err(storage_error("a member both expelled and gone")),
    }
}

/// What `expelled_at` and `left_at` store of a member.
pub(crate) fn absence_to_columns(
    absence: Option<Absence>,
) -> (Option<Timestamp>, Option<Timestamp>) {
    match absence {
        None => (None, None),
        Some(Absence::Expelled { since }) => (Some(since), None),
        Some(Absence::Left { since }) => (None, Some(since)),
    }
}

/// Rebuilds a member from the values of its row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn member_from_columns(
    organization_id: &str,
    account_id: &str,
    role: &str,
    absence: Option<Absence>,
    revision: i64,
    admission_revision: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<OrganizationMember, StorageError> {
    Ok(OrganizationMember::restore(
        OrganizationId::new(id_from_text(organization_id, "organization")?),
        AccountId::new(id_from_text(account_id, "account")?),
        role_from_text(role)?,
        absence,
        revision_from_column(revision)?,
        revision_from_column(admission_revision)?,
        created_at,
        updated_at,
    ))
}

/// Rebuilds a transfer of ownership from the values of its row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn transfer_from_columns(
    id: &str,
    organization_id: &str,
    offered_by: &str,
    recipient: &str,
    recipient_admission: i64,
    recipient_credentials: i64,
    offered_at: Timestamp,
    expires_at: Timestamp,
) -> Result<OwnershipTransfer, StorageError> {
    Ok(OwnershipTransfer::restore(
        OwnershipTransferId::new(id_from_text(id, "transfer")?),
        OrganizationId::new(id_from_text(organization_id, "organization")?),
        AccountId::new(id_from_text(offered_by, "account")?),
        AccountId::new(id_from_text(recipient, "account")?),
        revision_from_column(recipient_admission)?,
        revision_from_column(recipient_credentials)?,
        offered_at,
        expires_at,
    ))
}

/// An offer is saved with the two memberships it is between: anything else
/// is a mistake of the caller, reported before touching the database.
pub(crate) fn check_offer_is_between(
    transfer: &OwnershipTransfer,
    owner: &OrganizationMember,
    recipient: &OrganizationMember,
) -> Result<(), StorageError> {
    let between = owner.organization_id() == transfer.organization_id()
        && recipient.organization_id() == transfer.organization_id()
        && owner.account_id() == transfer.offered_by()
        && recipient.account_id() == transfer.recipient();
    if between {
        Ok(())
    } else {
        Err(storage_error("the transfer is not between these members"))
    }
}

/// A handover leaves an Admin and an Owner of one organization: anything
/// else is a mistake of the caller, reported before touching the database.
pub(crate) fn check_handover(
    previous_owner: &OrganizationMember,
    new_owner: &OrganizationMember,
) -> Result<(), StorageError> {
    let valid = previous_owner.organization_id() == new_owner.organization_id()
        && previous_owner.account_id() != new_owner.account_id()
        && previous_owner.role() == OrganizationRole::Admin
        && new_owner.role() == OrganizationRole::Owner;
    if valid {
        Ok(())
    } else {
        Err(storage_error(
            "a handover leaves an admin and an owner of one organization",
        ))
    }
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
