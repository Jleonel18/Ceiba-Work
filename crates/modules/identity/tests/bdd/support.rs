//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory account repository lives in `ceiba_identity::testing`.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use ceiba_identity::application::ports::{
    EventPublisher, PasswordHasher, SecurityError, StorageError, TeamCodeGenerator,
};
use ceiba_identity::domain::{IdentityEvent, Password, PasswordHash, TeamCode};
use ceiba_identity::testing::FakePasswordHasher;
use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};

/// Remembers every published event so the steps can assert on them.
#[derive(Debug, Default)]
pub struct RecordingEventPublisher {
    published: Mutex<Vec<IdentityEvent>>,
}

impl RecordingEventPublisher {
    pub fn published(&self) -> Vec<IdentityEvent> {
        self.published.lock().unwrap().clone()
    }
}

impl EventPublisher for RecordingEventPublisher {
    async fn publish(&self, event: IdentityEvent) -> Result<(), StorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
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

/// Hands out the team codes the scenario queued, in order. With none queued
/// it gives a fixed one, for scenarios that do not care.
#[derive(Debug, Default)]
pub struct QueuedTeamCodeGenerator {
    queued: Mutex<VecDeque<TeamCode>>,
}

impl QueuedTeamCodeGenerator {
    pub fn queue(&self, team_code: TeamCode) {
        self.queued.lock().unwrap().push_back(team_code);
    }
}

impl TeamCodeGenerator for QueuedTeamCodeGenerator {
    fn generate(&self) -> Result<TeamCode, SecurityError> {
        let queued = self.queued.lock().unwrap().pop_front();
        Ok(queued.unwrap_or_else(|| TeamCode::from_entropy([0; TeamCode::LENGTH])))
    }
}

/// The fake password hasher, counting how many times it hashes or verifies
/// a password: the slow work a login spends (E1-11). Both count, because a
/// login with no account hashes a password it does not need, so that it
/// takes as long as a check.
#[derive(Debug, Default)]
pub struct CountingPasswordHasher {
    inner: FakePasswordHasher,
    checks: AtomicUsize,
}

impl CountingPasswordHasher {
    /// Hashes and verifications so far.
    pub fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }
}

impl PasswordHasher for CountingPasswordHasher {
    fn hash(&self, password: &Password) -> Result<PasswordHash, SecurityError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        self.inner.hash(password)
    }

    fn verify(&self, plaintext: &str, hash: &PasswordHash) -> Result<bool, SecurityError> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        self.inner.verify(plaintext, hash)
    }
}
