use std::collections::HashMap;

use ceiba_insights::application::ports::ProjectPermission;
use ceiba_insights::application::{ActivityPage, ListProjectActivityError, ViewReportsError};
use ceiba_insights::domain::{
    AccountId, IssueRef, OrganizationId, ProjectId, Reports, SprintId, StatusId,
};
use ceiba_insights::testing::{InMemoryProjectAccess, InMemoryProjectLog};
use ceiba_kernel::{Id, Timestamp};
use cucumber::World;

#[derive(Debug, World)]
#[world(init = Self::new)]
pub struct InsightsWorld {
    pub organization: OrganizationId,
    pub project: ProjectId,
    pub accounts: HashMap<String, AccountId>,
    pub access: InMemoryProjectAccess,
    pub log: InMemoryProjectLog,
    /// The issues by their number.
    pub issues: HashMap<u32, IssueRef>,
    pub page: Option<Result<ActivityPage, ListProjectActivityError>>,
    /// By the name they were given first.
    pub statuses: HashMap<String, StatusId>,
    pub sprints: HashMap<String, SprintId>,
    pub reports: Option<Result<Reports, ViewReportsError>>,
}

pub fn new_id() -> Id {
    Id::new_v7(Timestamp::UNIX_EPOCH)
}

impl InsightsWorld {
    fn new() -> Self {
        Self {
            organization: OrganizationId::new(new_id()),
            project: ProjectId::new(new_id()),
            accounts: HashMap::new(),
            access: InMemoryProjectAccess::new(),
            log: InMemoryProjectLog::new(),
            issues: HashMap::new(),
            page: None,
            statuses: HashMap::new(),
            sprints: HashMap::new(),
            reports: None,
        }
    }

    pub fn account(&mut self, username: &str) -> AccountId {
        *self
            .accounts
            .entry(username.to_owned())
            .or_insert_with(|| AccountId::new(new_id()))
    }

    pub fn let_see(&mut self, username: &str, permission: ProjectPermission) {
        let account = self.account(username);
        self.access
            .answer(account, self.organization, self.project, permission);
    }
}
