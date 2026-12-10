use super::authorization::member_allowed_to;
use super::ports::{AccountRepository, OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationAction, OrganizationId};

/// Query use case for the other modules (D24): whether an account may do
/// an action in an organization. A module never imports the domain of
/// another, so the projects module asks this through a port of its own,
/// which the composition root implements with this use case.
///
/// The answer is the same authorization every use case of this module
/// does: the account exists and is active, it belongs to the organization
/// and is not expelled from it, and its role there allows the action
/// (`OrganizationRole::allows`). A plain `false` otherwise, whatever the
/// reason, so it says nothing about which accounts or organizations exist.
pub struct CheckOrganizationPermission<'a, A, O> {
    accounts: &'a A,
    organizations: &'a O,
}

impl<'a, A, O> CheckOrganizationPermission<'a, A, O>
where
    A: AccountRepository,
    O: OrganizationRepository,
{
    pub fn new(accounts: &'a A, organizations: &'a O) -> Self {
        Self {
            accounts,
            organizations,
        }
    }

    /// Whether `actor` may do `action` in `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        action: OrganizationAction,
    ) -> Result<bool, StorageError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            action,
        )
        .await?;
        Ok(allowed.is_some())
    }
}
