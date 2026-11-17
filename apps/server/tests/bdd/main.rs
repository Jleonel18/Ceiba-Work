//! Acceptance tests (BDD) of the delivery of events between modules
//! (E13-3, D29).
//!
//! Runs every Gherkin scenario under `tests/features/` against the real use
//! cases of identity and projects and the real reaction of the server, with
//! the in-memory adapters of both modules instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ceiba_identity::domain::OrganizationId;
use ceiba_identity::testing::{
    FakePasswordHasher, FakeSessionTokens, InMemoryAccountRepository,
    InMemoryKnownDeviceRepository, InMemoryLoginAttemptRepository, InMemorySessionRepository,
};
use ceiba_kernel::DeliveryReport;
use ceiba_kernel::Timestamp;
use ceiba_projects::testing::InMemoryProjectRepository;
use cucumber::World;
use support::{ControlledClock, Recorder, TickingClock};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, Default, World)]
pub struct ServerWorld {
    /// The identity module's storage: accounts, organizations and the
    /// change log its events are delivered from.
    pub accounts: InMemoryAccountRepository,
    pub sessions: InMemorySessionRepository,
    pub login_attempts: InMemoryLoginAttemptRepository,
    pub known_devices: InMemoryKnownDeviceRepository,
    pub tokens: FakeSessionTokens,
    pub hasher: FakePasswordHasher,
    /// The projects module's storage.
    pub projects: InMemoryProjectRepository,
    /// While on, every call to the projects storage fails.
    pub projects_failing: Arc<AtomicBool>,
    /// The clock of the use cases: moves one second every time it is read.
    pub clock: TickingClock,
    /// The clock of the delivery: only the scenario moves it.
    pub delivery_clock: ControlledClock,
    /// How many events a pass delivers at most; the default if unset.
    pub batch: Option<usize>,
    /// The event whose retry the scenario is waiting for, when it is not the
    /// last expulsion stored.
    pub waiting_event: Option<ceiba_kernel::Id>,
    /// The instant of the last pass in which an event failed.
    pub last_failure_at: Option<Timestamp>,
    /// The organization the scenario is about: the one "ana" founded.
    pub organization: Option<OrganizationId>,
    /// What the subscriber received, and the events it must fail on.
    pub recorder: Recorder,
    /// What the last pass of delivery reported.
    pub report: Option<DeliveryReport>,
    /// How many events of the projects module were stored at a moment the
    /// scenario marked, to tell which ones are new.
    pub project_events_before: Option<usize>,
}

fn main() {
    futures::executor::block_on(
        ServerWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
