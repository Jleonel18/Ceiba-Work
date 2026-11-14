//! How the use cases learn whether an account may work in an organization,
//! and whether its project memberships count (D25).

use super::ports::{OrganizationAccess, ProjectRepository, StorageError};
use crate::domain::{AccountId, Membership, OrganizationId, OrganizationStanding, Role};

/// Refreshes this module's copy of whether `account` may work in
/// `organization` with what the identity module stores now, and returns the
/// copy as it is stored afterwards: the newer of the two. Use it before a
/// change that the storage will check against the copy.
pub(super) async fn refresh_standing<P, O>(
    projects: &P,
    organizations: &O,
    account: AccountId,
    organization: OrganizationId,
) -> Result<OrganizationStanding, StorageError>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    let current = organizations.standing(account, organization).await?;
    projects.save_standing(&current).await?;
    Ok(projects
        .find_standing(organization, account)
        .await?
        .unwrap_or(current))
}

/// The standings of the admins among `members`, refreshed from the
/// identity module: the domain counts as admin only those whose membership
/// still counts under theirs (D25).
pub(super) async fn admin_standings<P, O>(
    projects: &P,
    organizations: &O,
    members: &[Membership],
    organization: OrganizationId,
) -> Result<Vec<OrganizationStanding>, StorageError>
where
    P: ProjectRepository,
    O: OrganizationAccess,
{
    let mut standings = Vec::new();
    for admin in members.iter().filter(|member| member.role() == Role::Admin) {
        standings.push(
            refresh_standing(projects, organizations, admin.account_id(), organization).await?,
        );
    }
    Ok(standings)
}
