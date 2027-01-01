use super::ports::{AccountRepository, OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationAction, OrganizationId, OrganizationMember, Username};

/// The membership the actor acts with, if the actor may do `action` in the
/// organization: its account exists and is active, it belongs to the
/// organization and is in it now, neither expelled (E1-7) nor gone (E18-9),
/// and its role there allows the action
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
    Ok(member.filter(|member| member.is_present() && member.role().allows(action)))
}

/// The membership in `organization` of the account with this username, if
/// it has one. A text that breaks the username rules is nobody's.
pub(crate) async fn member_named<A, O>(
    accounts: &A,
    organizations: &O,
    organization: OrganizationId,
    username: &str,
) -> Result<Option<OrganizationMember>, StorageError>
where
    A: AccountRepository,
    O: OrganizationRepository,
{
    let Ok(username) = Username::new(username) else {
        return Ok(None);
    };
    let Some(account) = accounts.find_by_username(&username).await? else {
        return Ok(None);
    };
    organizations.find_member(organization, account.id()).await
}
