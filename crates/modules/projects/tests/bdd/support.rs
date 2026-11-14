//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory project repository lives in `ceiba_projects::testing`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};
use ceiba_projects::application::ports::{EventPublisher, OrganizationAccess, StorageError};
use ceiba_projects::domain::{AccountId, OrganizationId, OrganizationStanding, ProjectEvent};

/// Remembers every published event so the steps can assert on them.
#[derive(Debug, Default)]
pub struct RecordingEventPublisher {
    published: Mutex<Vec<ProjectEvent>>,
}

impl RecordingEventPublisher {
    pub fn published(&self) -> Vec<ProjectEvent> {
        self.published.lock().unwrap().clone()
    }
}

impl EventPublisher for RecordingEventPublisher {
    async fn publish(&self, event: ProjectEvent) -> Result<(), StorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
    }
}

/// Answers what the identity module would: an account may create projects
/// and work in them only in the organizations the scenario says, as an
/// active member, and an organization's Owner is the one the scenario
/// says. Who that is (not expelled, account active) is the identity
/// module's business, and its own scenarios check it.
#[derive(Debug, Default)]
pub struct FakeOrganizationAccess {
    members: Mutex<HashSet<(AccountId, OrganizationId)>>,
    owners: Mutex<HashMap<OrganizationId, AccountId>>,
    /// The revision of each membership, which grows with every change of
    /// it, as in the identity module.
    revisions: Mutex<HashMap<(AccountId, OrganizationId), u32>>,
    /// The revision at which the current admission of each member began:
    /// when it joined, or when it was last readmitted.
    admissions: Mutex<HashMap<(AccountId, OrganizationId), u32>>,
}

impl FakeOrganizationAccess {
    /// `owner` founded `organization`, so it is also an active member.
    pub fn found(&self, owner: AccountId, organization: OrganizationId) {
        self.admit(owner, organization);
        self.owners.lock().unwrap().insert(organization, owner);
    }

    /// `actor` joins `organization`, or is readmitted: a new admission
    /// begins with the new revision.
    pub fn admit(&self, actor: AccountId, organization: OrganizationId) {
        self.members.lock().unwrap().insert((actor, organization));
        let revision = self.next_revision(actor, organization);
        self.admissions
            .lock()
            .unwrap()
            .insert((actor, organization), revision);
    }

    /// Expelled, deactivated: the identity module now answers no.
    pub fn revoke(&self, actor: AccountId, organization: OrganizationId) {
        self.members.lock().unwrap().remove(&(actor, organization));
        self.next_revision(actor, organization);
    }

    fn next_revision(&self, actor: AccountId, organization: OrganizationId) -> u32 {
        let mut revisions = self.revisions.lock().unwrap();
        let revision = revisions.entry((actor, organization)).or_default();
        *revision += 1;
        *revision
    }

    fn is_member(&self, actor: AccountId, organization: OrganizationId) -> bool {
        self.members
            .lock()
            .unwrap()
            .contains(&(actor, organization))
    }
}

impl OrganizationAccess for FakeOrganizationAccess {
    async fn may_create_projects(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        Ok(self.is_member(actor, organization))
    }

    async fn standing(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<OrganizationStanding, StorageError> {
        let revision = self
            .revisions
            .lock()
            .unwrap()
            .get(&(account, organization))
            .copied();
        let admission = self
            .admissions
            .lock()
            .unwrap()
            .get(&(account, organization))
            .copied()
            .unwrap_or_default();
        Ok(match revision {
            Some(revision) => OrganizationStanding::new(
                organization,
                account,
                self.is_member(account, organization),
                revision,
                admission,
            ),
            None => OrganizationStanding::outsider(organization, account),
        })
    }

    async fn owner_of(
        &self,
        organization: OrganizationId,
    ) -> Result<Option<AccountId>, StorageError> {
        Ok(self.owners.lock().unwrap().get(&organization).copied())
    }
}

/// A clock stopped at the instant the scenario sets.
#[derive(Debug)]
pub struct FixedClock {
    now: Mutex<Timestamp>,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            now: Mutex::new(Timestamp::UNIX_EPOCH),
        }
    }
}

impl FixedClock {
    pub fn set(&self, now: Timestamp) {
        *self.now.lock().unwrap() = now;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        *self.now.lock().unwrap()
    }
}

/// Hands out the identifiers the scenario queued, in order. With none
/// queued it generates a real one, for scenarios that do not care.
#[derive(Debug, Default)]
pub struct QueuedIdGenerator {
    queued: Mutex<VecDeque<Id>>,
}

impl QueuedIdGenerator {
    pub fn queue(&self, id: Id) {
        self.queued.lock().unwrap().push_back(id);
    }
}

impl IdGenerator for QueuedIdGenerator {
    fn generate(&self) -> Id {
        let queued = self.queued.lock().unwrap().pop_front();
        queued.unwrap_or_else(|| Id::new_v7(Timestamp::UNIX_EPOCH))
    }
}
