use super::ports::{OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, OrganizationRole};

/// Query use case for the other modules (D25): who the Owner of an
/// organization is. When an expelled member was the only admin of a
/// project, the projects module asks this through a port of its own, which
/// the composition root implements with this use case, and leaves the Owner
/// as the project's admin.
///
/// It has no actor: it is not a person's request, but the projects module
/// reacting to an expulsion that was already authorized. An organization
/// always has exactly one Owner, who can be neither expelled nor
/// deactivated without transferring the ownership first; `None` means the
/// organization does not exist.
pub struct FindOrganizationOwner<'a, O> {
    organizations: &'a O,
}

impl<'a, O> FindOrganizationOwner<'a, O>
where
    O: OrganizationRepository,
{
    pub fn new(organizations: &'a O) -> Self {
        Self { organizations }
    }

    /// The account of the Owner of `organization`.
    pub async fn execute(
        &self,
        organization: OrganizationId,
    ) -> Result<Option<AccountId>, StorageError> {
        let members = self.organizations.list_members(organization).await?;
        Ok(members
            .iter()
            .find(|member| member.role() == OrganizationRole::Owner)
            .map(|member| member.account_id()))
    }
}
