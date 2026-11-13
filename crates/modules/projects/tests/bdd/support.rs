//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory project repository lives in `ceiba_projects::testing`.

use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;

use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};
use ceiba_projects::application::ports::{EventPublisher, OrganizationAccess, StorageError};
use ceiba_projects::domain::{AccountId, OrganizationId, ProjectEvent};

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
/// only in the organizations the scenario says. Who that is (an active,
/// not expelled member) is the identity module's business, and its own
/// scenarios check it.
#[derive(Debug, Default)]
pub struct FakeOrganizationAccess {
    creators: Mutex<HashSet<(AccountId, OrganizationId)>>,
}

impl FakeOrganizationAccess {
    pub fn allow_creating_projects(&self, actor: AccountId, organization: OrganizationId) {
        self.creators.lock().unwrap().insert((actor, organization));
    }
}

impl OrganizationAccess for FakeOrganizationAccess {
    async fn may_create_projects(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        Ok(self
            .creators
            .lock()
            .unwrap()
            .contains(&(actor, organization)))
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
