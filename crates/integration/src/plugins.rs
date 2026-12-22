//! What plugins asks of identity (E11-4, D71).

use ceiba_identity::application::CheckOrganizationPermission;
use ceiba_identity::application::ports::{AccountRepository, OrganizationRepository};
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, OrganizationAction, OrganizationId as IdentityOrganizationId,
};
use ceiba_plugins::application::ports::{PluginAccess, StorageError};
use ceiba_plugins::domain::{AccountId, OrganizationId};

use crate::IdentityOrganizationAccess;

impl<A, O> PluginAccess for IdentityOrganizationAccess<A, O>
where
    A: AccountRepository + Sync,
    O: OrganizationRepository + Sync,
{
    async fn may_manage_plugins(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        CheckOrganizationPermission::new(&self.accounts, &self.organizations)
            .execute(
                IdentityAccountId::new(actor.as_id()),
                IdentityOrganizationId::new(organization.as_id()),
                OrganizationAction::ManagePlugins,
            )
            .await
            .map_err(|error| StorageError {
                message: error.message,
            })
    }
}
