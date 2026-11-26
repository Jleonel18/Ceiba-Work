use ceiba_kernel::Timestamp;

use super::issue::IssueId;
use super::references::AccountId;

/// An account's preference to watch an issue (E4-7, D50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watcher {
    issue_id: IssueId,
    account_id: AccountId,
    since: Timestamp,
}

impl Watcher {
    pub fn new(issue_id: IssueId, account_id: AccountId, since: Timestamp) -> Self {
        Self {
            issue_id,
            account_id,
            since,
        }
    }

    pub fn issue_id(&self) -> IssueId {
        self.issue_id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    pub fn since(&self) -> Timestamp {
        self.since
    }
}
