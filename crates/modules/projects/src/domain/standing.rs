use super::references::{AccountId, OrganizationId};

/// Whether an account may work in an organization, as this module keeps it
/// (D25): its own copy of what the identity module decides, refreshed every
/// time a membership of the organization changes there. The storage checks
/// it in the same atomic save as the memberships of a project, so nobody
/// who may not work in the organization is added, and nobody who may work
/// in it again is removed for an old expulsion, whatever the storage.
///
/// The version is the revision of the membership in the identity module:
/// of two standings of one account and organization, the one with the
/// greater version is the newer, so an answer that arrives late never
/// overwrites a newer one. The admission is the revision at which the
/// current period of the account in the organization began (when it
/// joined, or when it was last readmitted): a project membership granted
/// within another admission no longer counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrganizationStanding {
    organization_id: OrganizationId,
    account_id: AccountId,
    may_work: bool,
    version: u32,
    admission: u32,
}

impl OrganizationStanding {
    pub fn new(
        organization_id: OrganizationId,
        account_id: AccountId,
        may_work: bool,
        version: u32,
        admission: u32,
    ) -> Self {
        Self {
            organization_id,
            account_id,
            may_work,
            version,
            admission,
        }
    }

    /// An account that is not a member of the organization: it may not
    /// work in it, and any standing from a membership is newer.
    pub fn outsider(organization_id: OrganizationId, account_id: AccountId) -> Self {
        Self::new(organization_id, account_id, false, 0, 0)
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    /// Active account, member of the organization, not expelled.
    pub fn may_work(&self) -> bool {
        self.may_work
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    /// The revision at which the current period of the account in the
    /// organization began.
    pub fn admission(&self) -> u32 {
        self.admission
    }

    /// Whether this standing replaces `stored`: the same account and
    /// organization, and a greater version.
    pub fn supersedes(&self, stored: &Self) -> bool {
        self.organization_id == stored.organization_id
            && self.account_id == stored.account_id
            && self.version > stored.version
    }
}

#[cfg(test)]
mod tests {
    use ceiba_kernel::{Id, Timestamp};

    use super::*;

    fn ids() -> (OrganizationId, AccountId) {
        (
            OrganizationId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
        )
    }

    #[test]
    fn only_a_greater_version_of_the_same_account_supersedes() {
        let (organization, account) = ids();
        let member = OrganizationStanding::new(organization, account, true, 1, 1);
        let expelled = OrganizationStanding::new(organization, account, false, 2, 1);

        assert!(expelled.supersedes(&member));
        assert!(!member.supersedes(&expelled));
        assert!(!member.supersedes(&member));
        let (other_organization, other_account) = ids();
        assert!(!expelled.supersedes(&OrganizationStanding::outsider(other_organization, account)));
        assert!(!expelled.supersedes(&OrganizationStanding::outsider(organization, other_account)));
    }

    #[test]
    fn any_membership_supersedes_an_outsider() {
        let (organization, account) = ids();
        let outsider = OrganizationStanding::outsider(organization, account);

        assert!(!outsider.may_work());
        assert!(OrganizationStanding::new(organization, account, true, 1, 1).supersedes(&outsider));
    }
}
