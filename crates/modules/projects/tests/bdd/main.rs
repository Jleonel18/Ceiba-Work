//! Acceptance tests (BDD) of the projects module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use std::collections::HashMap;

use ceiba_projects::application::{
    AddProjectMemberError, CreateProjectError, ListMyProjectsError, OpenProjectError,
    OpenedProject, ProjectSummary, RemoveProjectMemberError,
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
    /// Result of the last attempt to add or remove a member (E3-1).
    pub member_operation: Option<Result<(), MemberRejection>>,
    /// Results of the member operations attempted at the same time.
    pub simultaneous_member_operations: Vec<Result<(), MemberRejection>>,
}

/// Why adding or removing a member was refused, whichever of the two it
/// was: the scenarios say «la operación se rechaza porque…» for both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberRejection {
    NotAllowed,
    NotFound,
    NotInOrganization,
    AlreadyMember,
    NotMember,
    LastAdmin,
    Changed,
}

impl From<AddProjectMemberError> for MemberRejection {
    fn from(error: AddProjectMemberError) -> Self {
        match error {
            AddProjectMemberError::NotAllowed => Self::NotAllowed,
            AddProjectMemberError::NotFound => Self::NotFound,
            AddProjectMemberError::NotInOrganization => Self::NotInOrganization,
            AddProjectMemberError::AlreadyMember => Self::AlreadyMember,
            AddProjectMemberError::Changed => Self::Changed,
            AddProjectMemberError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<RemoveProjectMemberError> for MemberRejection {
    fn from(error: RemoveProjectMemberError) -> Self {
        match error {
            RemoveProjectMemberError::NotAllowed => Self::NotAllowed,
            RemoveProjectMemberError::NotFound => Self::NotFound,
            RemoveProjectMemberError::NotMember => Self::NotMember,
            RemoveProjectMemberError::LastAdmin => Self::LastAdmin,
            RemoveProjectMemberError::Changed => Self::Changed,
            RemoveProjectMemberError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

fn main() {
    futures::executor::block_on(
        ProjectsWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
