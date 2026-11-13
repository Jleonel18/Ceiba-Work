use super::ports::{AccountRepository, OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationAction, OrganizationId, OrganizationMember};

/// The membership the actor acts with, if the actor may do `action` in the
/// organization: its account exists and is active, it belongs to the
/// organization and is not expelled from it (E1-7), and its role there
/// allows the action
/// (`OrganizationRole::allows`). `None` otherwise, whatever the reason, so a
/// refusal says nothing about which accounts or organizations exist.
///
/// Every use case that acts on an organization authorizes through here.
pub(crate) async fn member_allowed_to<A, O>(
    accounts: &A,
    organizations: &O,
    actor: AccountId,
    organization: OrganizationId,
    action: OrganizationAction,
) -> Result<Option<OrganizationMember>, StorageError>
where
    A: AccountRepository,
    O: OrganizationRepository,
{
    let active = accounts
        .find_by_id(actor)
        .await?
        .is_some_and(|account| account.is_active());
    if !active {
        return Ok(None);
    }
    let member = organizations.find_member(organization, actor).await?;
    Ok(member.filter(|member| !member.is_expelled() && member.role().allows(action)))
}
