//! Acceptance tests (BDD) of the identity module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use ceiba_identity::application::RegisterAccountError;
use ceiba_identity::application::ports::SaveOutcome;
use cucumber::World;
use support::{
    FakePasswordHasher, FixedClock, InMemoryAccountRepository, QueuedIdGenerator,
    RecordingEventPublisher,
};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, Default, World)]
pub struct IdentityWorld {
    pub accounts: InMemoryAccountRepository,
    pub hasher: FakePasswordHasher,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: QueuedIdGenerator,
    /// Result of the last registration attempt.
    pub registration: Option<Result<(), RegisterAccountError>>,
    /// Results of the registrations attempted at the same time.
    pub simultaneous: Vec<Result<(), RegisterAccountError>>,
    /// Outcomes of the accounts saved straight through the repository.
    pub saves: Vec<SaveOutcome>,
}

fn main() {
    futures::executor::block_on(
        IdentityWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
