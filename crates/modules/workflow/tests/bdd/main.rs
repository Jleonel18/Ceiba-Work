//! Acceptance tests (BDD) of the workflow module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use std::collections::HashMap;

use ceiba_kernel::{SystemClock, UuidV7Generator};
use ceiba_workflow::application::{
    ConfigureWorkflowError, ProjectCreatedNotice, RemovalOutcome, ResumeStatusRemovalError,
    ViewWorkflowError,
};
use ceiba_workflow::domain::{
    AccountId, OrganizationId, ProjectId, RetirementMark, StatusCategory, StatusId,
    StatusNameViolation, Workflow, WorkflowViolation,
};
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use cucumber::World;
use cucumber::tag::Ext as _;
use support::{FakeIssues, FakeProjectAccess, FakeSprints, FixedClock, RecordingEventPublisher};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, World)]
pub struct WorkflowWorld {
    pub workflows: InMemoryWorkflowRepository,
    pub access: FakeProjectAccess,
    pub issues: FakeIssues,
    pub sprints: FakeSprints,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: UuidV7Generator<SystemClock>,
    /// The organization every project of the scenarios belongs to.
    pub organization: OrganizationId,
    /// How many events were published before the change of the columns the
    /// scenario is about.
    pub events_before: usize,
    /// The accounts of the scenario, by username.
    pub accounts: HashMap<String, AccountId>,
    /// The projects of the scenario, by key, with the notice their creation
    /// sent.
    pub projects: HashMap<String, ProjectCreatedNotice>,
    /// What the last query of a workflow answered.
    pub viewed: Option<Result<Workflow, Rejection>>,
    /// What the last change of a workflow answered.
    pub changed: Option<Result<Workflow, Rejection>>,
    /// What the changes attempted at the same time answered.
    pub simultaneous: Vec<Result<Workflow, Rejection>>,
    /// The status the last removal was about, with its name.
    pub removing: Option<(ProjectId, StatusId, String)>,
    /// A removal whose process stopped halfway (D42).
    pub stalled: Option<Stalled>,
    /// What the last reaction to `StatusRetiring` answered.
    pub reaction: Option<Result<RemovalOutcome, ResumeStatusRemovalError>>,
}

/// A removal left halfway: who started it and its mark (D42).
#[derive(Debug, Clone, Copy)]
pub struct Stalled {
    pub actor: AccountId,
    pub project: ProjectId,
    pub status: StatusId,
    pub mark: RetirementMark,
}

impl Default for WorkflowWorld {
    fn default() -> Self {
        let ids = UuidV7Generator::new(SystemClock);
        let workflows = InMemoryWorkflowRepository::new();
        let clock = FixedClock::default();
        Self {
            issues: FakeIssues::new(clock.clone(), workflows.clone()),
            workflows,
            sprints: FakeSprints::default(),
            access: FakeProjectAccess::default(),
            events: RecordingEventPublisher::default(),
            clock,
            organization: OrganizationId::new(ceiba_kernel::IdGenerator::generate(&ids)),
            ids,
            events_before: 0,
            accounts: HashMap::new(),
            projects: HashMap::new(),
            viewed: None,
            changed: None,
            simultaneous: Vec::new(),
            removing: None,
            stalled: None,
            reaction: None,
        }
    }
}

/// Why seeing or changing a workflow was refused, whichever it was: the
/// scenarios say «la operación se rechaza porque…» for all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    NotAllowed,
    NotFound,
    NotPrepared,
    Violation(WorkflowViolation),
    Changed,
    StatusHasIssues,
    SprintActive,
    /// The storage failed: the reason is not something a person decides.
    Storage,
}

impl Rejection {
    /// The reason as the scenarios word it.
    pub fn from_words(words: &str) -> Self {
        use WorkflowViolation as V;
        match words {
            "no tiene permiso" => Self::NotAllowed,
            "el proyecto no se encuentra" => Self::NotFound,
            "el flujo cambió mientras tanto" => Self::Changed,
            "el estado tiene tareas" => Self::StatusHasIssues,
            "el estado se está retirando" => Self::Violation(V::StatusRetiring),
            "ya hay un estado con ese nombre" => Self::Violation(V::NameTaken),
            "el nombre del estado está vacío" => {
                Self::Violation(V::Name(StatusNameViolation::Empty))
            }
            "el nombre del estado tiene más de 40 caracteres" => {
                Self::Violation(V::Name(StatusNameViolation::TooLong))
            }
            "el estado no se encuentra" => Self::Violation(V::StatusNotFound),
            "el estado no es del grupo hecho" => Self::Violation(V::NotDone),
            "es el estado hecho por defecto" => Self::Violation(V::IsDefaultDone),
            "ya es el estado hecho por defecto" => Self::Violation(V::AlreadyDefaultDone),
            "el orden no incluye todos los estados" => Self::Violation(V::IncompleteOrder),
            "el estado ya tiene ese nombre" => Self::Violation(V::SameName),
            "el estado ya está en ese grupo" => Self::Violation(V::SameCategory),
            "los estados ya están en ese orden" => Self::Violation(V::SameOrder),
            "ese orden parte una columna" => Self::Violation(V::SplitColumn),
            "el nombre de la columna está vacío" => {
                Self::Violation(V::ColumnName(StatusNameViolation::Empty))
            }
            "el nombre de la columna tiene más de 40 caracteres" => {
                Self::Violation(V::ColumnName(StatusNameViolation::TooLong))
            }
            "una columna se quedaría sin estados" => Self::Violation(V::EmptyColumn),
            "las columnas ya están así" => Self::Violation(V::SameColumns),
            "el tablero ya funciona así" => Self::Violation(V::SameBoardMode),
            "hay un sprint activo" => Self::SprintActive,
            "el límite está fuera de rango" => Self::Violation(V::ColumnLimitOutOfRange),
            "el grupo por hacer se quedaría sin estados" => {
                Self::Violation(V::CategoryLeftEmpty(StatusCategory::ToDo))
            }
            "el grupo en curso se quedaría sin estados" => {
                Self::Violation(V::CategoryLeftEmpty(StatusCategory::InProgress))
            }
            "el grupo hecho se quedaría sin estados" => {
                Self::Violation(V::CategoryLeftEmpty(StatusCategory::Done))
            }
            other => panic!("unknown reason {other:?}"),
        }
    }
}

impl From<ViewWorkflowError> for Rejection {
    fn from(error: ViewWorkflowError) -> Self {
        match error {
            ViewWorkflowError::NotAllowed => Self::NotAllowed,
            ViewWorkflowError::NotFound => Self::NotFound,
            ViewWorkflowError::NotPrepared => Self::NotPrepared,
            ViewWorkflowError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<ConfigureWorkflowError> for Rejection {
    fn from(error: ConfigureWorkflowError) -> Self {
        match error {
            ConfigureWorkflowError::NotAllowed => Self::NotAllowed,
            ConfigureWorkflowError::NotFound => Self::NotFound,
            ConfigureWorkflowError::NotPrepared => Self::NotPrepared,
            ConfigureWorkflowError::Violation(violation) => Self::Violation(violation),
            ConfigureWorkflowError::Changed => Self::Changed,
            ConfigureWorkflowError::StatusHasIssues => Self::StatusHasIssues,
            ConfigureWorkflowError::SprintActive => Self::SprintActive,
            ConfigureWorkflowError::Storage(_) => Self::Storage,
        }
    }
}

/// The project ids of the scenario never collide with another module's:
/// here they are only identifiers.
pub fn project_id(world: &WorkflowWorld, key: &str) -> ProjectId {
    world
        .projects
        .get(key)
        .unwrap_or_else(|| panic!("no project with key {key:?}"))
        .project
}

fn main() {
    // `--name` and `--tags` would replace the filter below instead of
    // narrowing it, so they are taken out and applied inside it.
    let mut cli = cucumber::cli::Opts::<_, _, _, cucumber::cli::Empty>::parsed();
    let by_name = cli.re_filter.take();
    let by_tags = cli.tags_filter.take();
    futures::executor::block_on(
        WorkflowWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .with_cli(cli)
            // `@pendiente`: scenarios written before the story that makes
            // them pass (BDD, CLAUDE.md); that story removes the tag.
            .filter_run_and_exit(
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features"),
                move |feature, rule, scenario| {
                    let tags = || {
                        feature
                            .tags
                            .iter()
                            .chain(rule.iter().flat_map(|rule| &rule.tags))
                            .chain(&scenario.tags)
                    };
                    let chosen = match (&by_name, &by_tags) {
                        (Some(name), _) => name.is_match(&scenario.name),
                        (None, Some(tags_filter)) => tags_filter.eval(tags()),
                        (None, None) => true,
                    };
                    chosen && !tags().any(|tag| tag == "pendiente")
                },
            ),
    );
}
