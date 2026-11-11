//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory account repository lives in `ceiba_identity::testing`.

use std::collections::VecDeque;
use std::sync::Mutex;

use ceiba_identity::application::ports::{
    EventPublisher, PasswordHasher, StorageError, TeamCodeGenerator,
};
use ceiba_identity::domain::{IdentityEvent, Password, PasswordHash, TeamCode};
use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};

/// Fast, predictable stand-in for Argon2id: prefixes the plaintext.
#[derive(Debug, Default)]
pub struct FakePasswordHasher;

impl PasswordHasher for FakePasswordHasher {
    fn hash(&self, password: &Password) -> PasswordHash {
        PasswordHash::new(format!("hashed:{}", password.expose()))
    }
}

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
    fn generate(&self) -> TeamCode {
        let queued = self.queued.lock().unwrap().pop_front();
        queued.unwrap_or_else(|| TeamCode::from_entropy([0; TeamCode::LENGTH]))
    }
}
