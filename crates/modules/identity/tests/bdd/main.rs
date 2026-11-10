//! Acceptance tests (BDD) of the identity module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use ceiba_identity::application::RegisterAccountError;
use cucumber::World;
use support::{FakePasswordHasher, InMemoryAccountRepository, RecordingEventPublisher};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, Default, World)]
pub struct IdentityWorld {
    pub accounts: InMemoryAccountRepository,
    pub hasher: FakePasswordHasher,
    pub events: RecordingEventPublisher,
    /// Result of the last registration attempt.
    pub registration: Option<Result<(), RegisterAccountError>>,
}

fn main() {
    futures::executor::block_on(
        IdentityWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
