use std::collections::HashMap;

use ceiba_kernel::{Clock, IdGenerator, Timestamp, UuidV7Generator};
use ceiba_search::application::{FoundIssues, SearchIssuesError};
use ceiba_search::domain::{AccountId, OrganizationId, ProjectId, Query, QueryError, Searchable};
use ceiba_search::testing::{InMemoryProjectAccess, InMemorySearchableIssues};
use cucumber::World;

use crate::importing::CsvWorld;

/// The clock stopped at the instant of the scenario.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub Timestamp);

impl Default for FixedClock {
    fn default() -> Self {
        Self(Timestamp::UNIX_EPOCH)
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[derive(Debug, World)]
pub struct SearchWorld {
    /// What reading the last text gave.
    pub read: Option<Result<Query, QueryError>>,
    pub clock: FixedClock,
    pub ids: UuidV7Generator<FixedClock>,
    pub organization: OrganizationId,
    pub project: ProjectId,
    pub accounts: HashMap<String, AccountId>,
    pub access: InMemoryProjectAccess,
    pub issues: InMemorySearchableIssues,
    /// What the project holds, stored again before each search.
    pub searchable: Searchable,
    pub found: Option<Result<FoundIssues, SearchIssuesError>>,
    pub csv: CsvWorld,
}

impl Default for SearchWorld {
    fn default() -> Self {
        let ids = UuidV7Generator::new(FixedClock::default());
        Self {
            read: None,
            clock: FixedClock::default(),
            organization: OrganizationId::new(ids.generate()),
            project: ProjectId::new(ids.generate()),
            ids,
            accounts: HashMap::new(),
            access: InMemoryProjectAccess::new(),
            issues: InMemorySearchableIssues::new(),
            searchable: Searchable::default(),
            found: None,
            csv: CsvWorld::default(),
        }
    }
}

impl SearchWorld {
    pub fn account(&mut self, username: &str) -> AccountId {
        if let Some(account) = self.accounts.get(username) {
            return *account;
        }
        let account = AccountId::new(self.ids.generate());
        self.accounts.insert(username.to_owned(), account);
        account
    }
}
