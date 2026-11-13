//! Acceptance tests (BDD) of the projects module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use std::collections::HashMap;

use ceiba_projects::application::{
    CreateProjectError, ListMyProjectsError, OpenProjectError, OpenedProject, ProjectSummary,
};
use ceiba_projects::domain::{AccountId, OrganizationId};
use ceiba_projects::testing::InMemoryProjectRepository;
use cucumber::World;
use support::{FakeOrganizationAccess, FixedClock, QueuedIdGenerator, RecordingEventPublisher};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, Default, World)]
pub struct ProjectsWorld {
    pub projects: InMemoryProjectRepository,
    pub organization_access: FakeOrganizationAccess,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: QueuedIdGenerator,
    /// The organizations of the scenario, by name.
    pub organizations: HashMap<String, OrganizationId>,
    /// The accounts of the scenario, by username.
    pub accounts: HashMap<String, AccountId>,
    /// Result of the last attempt to create a project.
    pub creation: Option<Result<(), CreateProjectError>>,
    /// Results of the creations attempted at the same time.
    pub simultaneous_creations: Vec<Result<(), CreateProjectError>>,
    /// Result of the last attempt to list one's projects (E2-2).
    pub project_list: Option<Result<Vec<ProjectSummary>, ListMyProjectsError>>,
    /// Result of the last attempt to open a project (E2-2).
    pub opened: Option<Result<OpenedProject, OpenProjectError>>,
}

fn main() {
    futures::executor::block_on(
        ProjectsWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
