use super::authorization::member_allowed_to;
use super::ports::{AccountRepository, OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationAction, OrganizationId};

/// Whether a member may work in the projects of its organization, and the
/// revision of its membership that answer comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberStanding {
    /// `OrganizationAction::UseProjects`: active account, member, not
    /// expelled.
    pub may_use_projects: bool,
    /// The revision of the membership. It grows with every change of it
    /// (expelled, readmitted, another role), so of two answers the one with
    /// the greater revision is the newer.
    pub revision: u32,
}

/// Query use case for the other modules (D25): the standing of an account
/// in an organization. The projects module keeps its own copy of who may
/// work in each organization, so that it can check it in the same atomic
/// save as its memberships, whatever the storage; it refreshes that copy
/// with this query every time the identity module tells it that a
/// membership changed, and keeps the answer with the greater revision.
///
/// It has no actor: it is not a person's request, but the projects module
/// reacting to an event. `None` when the account is not a member.
///
/// Known limit: deactivating an account (E1-10) does not change the
/// revision of its memberships yet; when that story arrives it must, or the
/// copy would ignore it.
pub struct FindMemberStanding<'a, A, O> {
    accounts: &'a A,
    organizations: &'a O,
}

impl<'a, A, O> FindMemberStanding<'a, A, O>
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

    /// The standing of `account` in `organization`.
    pub async fn execute(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<Option<MemberStanding>, StorageError> {
        let Some(member) = self
            .organizations
            .find_member(organization, account)
            .await?
        else {
            return Ok(None);
        };
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            account,
            organization,
            OrganizationAction::UseProjects,
        )
        .await?;
        Ok(Some(MemberStanding {
            may_use_projects: allowed.is_some(),
            revision: member.revision(),
        }))
    }
}
