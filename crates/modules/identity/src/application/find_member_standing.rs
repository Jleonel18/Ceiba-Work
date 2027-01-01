use super::ports::{AccountRepository, OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationAction, OrganizationId};

/// Whether a member may work in the projects of its organization, and the
/// revision of its membership that answer comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberStanding {
    /// `OrganizationAction::UseProjects`: active account, member, neither
    /// expelled nor gone.
    pub may_use_projects: bool,
    /// The revision of the membership. It grows with every change of it
    /// (expelled, readmitted, gone, another role), so of two answers the one with
    /// the greater revision is the newer.
    pub revision: u32,
    /// The revision at which the current period of the member began: when
    /// it joined, was last readmitted or last came back. Whatever the projects
    /// module granted before it no longer counts.
    pub admission_revision: u32,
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
/// Deactivating or reactivating an account (E1-10, D103) calls
/// `OrganizationMember::account_activation_changed` on every membership of
/// the account, so the answer takes a new revision and the copy sees it.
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
        // The answer and its revision come from this one reading of the
        // membership: reading it again could mix a readmission with the
        // revision of the expulsion, which the projects module would then
        // discard as not newer. Same rule as `member_allowed_to`.
        let active = self
            .accounts
            .find_by_id(account)
            .await?
            .is_some_and(|account| account.is_active());
        let allowed =
            active && member.is_present() && member.role().allows(OrganizationAction::UseProjects);
        Ok(Some(MemberStanding {
            may_use_projects: allowed,
            revision: member.revision(),
            admission_revision: member.admission_revision(),
        }))
    }
}
