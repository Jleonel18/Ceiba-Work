//! Acceptance tests (BDD) of the issues module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use std::collections::HashMap;

use ceiba_issues::application::{CreateIssueError, CreatedIssue};
use ceiba_issues::domain::{AccountId, IssueViolation, OrganizationId, ProjectId, TitleViolation};
use ceiba_issues::testing::InMemoryIssueRepository;
use cucumber::World;
use support::{
    FakeProjectAccess, FakeWorkflows, FixedClock, QueuedIdGenerator, RecordingEventPublisher,
};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, World)]
pub struct IssuesWorld {
    pub issues: InMemoryIssueRepository,
    pub access: FakeProjectAccess,
    pub workflows: FakeWorkflows,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: QueuedIdGenerator,
    /// The organization every project of the scenarios belongs to.
    pub organization: OrganizationId,
    /// The accounts of the scenario, by username.
    pub accounts: HashMap<String, AccountId>,
    /// The organization each account works in, when it is not
    /// [`IssuesWorld::organization`].
    pub elsewhere: HashMap<AccountId, OrganizationId>,
    /// The projects of the scenario, by key.
    pub projects: HashMap<String, ProjectId>,
    /// What the last creation answered.
    pub created: Option<Result<CreatedIssue, Rejection>>,
    /// What the creations attempted at the same time answered.
    pub simultaneous: Vec<Result<CreatedIssue, Rejection>>,
}

impl Default for IssuesWorld {
    fn default() -> Self {
        let ids = QueuedIdGenerator::default();
        Self {
            issues: InMemoryIssueRepository::new(),
            access: FakeProjectAccess::default(),
            workflows: FakeWorkflows::default(),
            events: RecordingEventPublisher::default(),
            clock: FixedClock::default(),
            organization: OrganizationId::new(ids.fresh()),
            ids,
            accounts: HashMap::new(),
            elsewhere: HashMap::new(),
            projects: HashMap::new(),
            created: None,
            simultaneous: Vec::new(),
        }
    }
}

/// Why creating an issue was refused: the scenarios say «la operación se
/// rechaza porque…» for all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    NotAllowed,
    NotFound,
    NotPrepared,
    Violation(IssueViolation),
}

impl Rejection {
    /// The reason as the scenarios word it.
    pub fn from_words(words: &str) -> Self {
        use IssueViolation as V;
        match words {
            "no tiene permiso" => Self::NotAllowed,
            "el proyecto no se encuentra" => Self::NotFound,
            "el flujo del proyecto todavía no está preparado" => Self::NotPrepared,
            "el título está vacío" => Self::Violation(V::Title(TitleViolation::Empty)),
            "el título tiene más de 255 caracteres" => {
                Self::Violation(V::Title(TitleViolation::TooLong))
            }
            "una subtarea necesita una tarea padre" => Self::Violation(V::SubtaskWithoutParent),
            "el padre de una subtarea no puede ser una épica ni otra subtarea" => {
                Self::Violation(V::SubtaskParentNotAllowed)
            }
            "una épica no puede tener padre" => Self::Violation(V::EpicWithParent),
            "el padre de una historia, una tarea o un error tiene que ser una épica" => {
                Self::Violation(V::ParentNotEpic)
            }
            "la tarea padre no se encuentra" => Self::Violation(V::ParentNotFound),
            other => panic!("unknown reason {other:?}"),
        }
    }
}

impl From<CreateIssueError> for Rejection {
    fn from(error: CreateIssueError) -> Self {
        match error {
            CreateIssueError::NotAllowed => Self::NotAllowed,
            CreateIssueError::NotFound => Self::NotFound,
            CreateIssueError::NotPrepared => Self::NotPrepared,
            CreateIssueError::Violation(violation) => Self::Violation(violation),
            CreateIssueError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

pub fn project_id(world: &IssuesWorld, key: &str) -> ProjectId {
    *world
        .projects
        .get(key)
        .unwrap_or_else(|| panic!("no project with key {key:?}"))
}

fn main() {
    futures::executor::block_on(
        IssuesWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
