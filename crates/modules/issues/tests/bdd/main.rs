//! Acceptance tests (BDD) of the issues module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod attachments;
mod backlog;
mod bulk;
mod comments;
mod dependencies;
mod sprints;
mod steps;
mod support;
mod versions;
mod watchers;

use std::collections::HashMap;

use ceiba_issues::application::ports::StorageError;
use ceiba_issues::application::{
    AddCommentError, BulkError, BulkOutcome, CreateIssueError, DeleteIssueError, EditIssueError,
    HistoryPage, KeyedIssue, ListIssueCommentsError, ListIssueHistoryError, ListIssueWatchersError,
    ListIssuesError, RankIssueError, TransitionIssueError, UnwatchIssueError, WatchIssueError,
};
use ceiba_issues::domain::{
    AccountId, AttachmentId, AttachmentViolation, Comment, CommentViolation, DateViolation,
    IssueId, IssueViolation, LabelViolation, OrganizationId, ProjectId, Rank, RetireAnswer,
    TitleViolation, Watcher,
};
use ceiba_issues::testing::InMemoryIssueRepository;
use cucumber::World;
use cucumber::tag::Ext as _;
use support::{
    FakeProjectAccess, FakeSprints, FakeVersions, FakeWorkflows, FixedClock, QueuedIdGenerator,
    RecordingEventPublisher,
};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, World)]
pub struct IssuesWorld {
    pub issues: InMemoryIssueRepository,
    pub access: FakeProjectAccess,
    pub workflows: FakeWorkflows,
    /// The sprints of the planning module, as issues asks about them (D55).
    pub sprints: FakeSprints,
    /// The sprints of the scenario, by name (D55).
    pub sprint_names: HashMap<String, ceiba_issues::domain::SprintId>,
    /// The versions of the planning module, as issues asks about them (D84).
    pub versions: FakeVersions,
    /// The versions of the scenario, by name (D84).
    pub version_names: HashMap<String, ceiba_issues::domain::VersionId>,
    /// The last version released, as `VersionReleased` tells issues.
    pub released: Option<ceiba_issues::application::ReleasedVersion>,
    /// The last sprint closed, as `SprintClosed` tells issues (E6-3).
    pub closed: Option<ceiba_issues::application::ClosedSprint>,
    /// How many changes of the sprint were stored before the last delivery.
    pub changes_before_delivery: usize,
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
    pub created: Option<Result<KeyedIssue, Rejection>>,
    /// What the last query of the issues of a project answered (D43).
    pub listed: Option<Result<Vec<KeyedIssue>, Rejection>>,
    /// What the last edit answered (E4-2).
    pub edited: Option<Result<KeyedIssue, Rejection>>,
    /// What the last move answered (E4-3).
    pub moved: Option<Result<KeyedIssue, Rejection>>,
    /// The rank of the issue before the most recent move request (E5-4).
    pub rank_before_move: Option<Rank>,
    /// What the last deletion answered (E4-8).
    pub deleted: Option<Result<(), Rejection>>,
    /// What the last change or deletion of many issues answered (E8-4).
    pub bulk: Option<Result<BulkOutcome, Rejection>>,
    /// How many events there were at some point of the scenario (E8-4).
    pub events_noted: usize,
    /// Which of the two answers above came last, so «la operación se
    /// rechaza…» checks the most recent operation.
    pub last: Option<LastOperation>,
    /// What the creations attempted at the same time answered.
    pub simultaneous: Vec<Result<KeyedIssue, Rejection>>,
    /// What the last request to retire a status answered (D42).
    pub retired: Option<Result<RetireAnswer, StorageError>>,
    /// What the last comment wrote (E4-4, D49).
    pub commented: Option<Result<Comment, Rejection>>,
    /// What the last read of the comments answered (E4-4, D49).
    pub listed_comments: Option<Result<Vec<Comment>, Rejection>>,
    /// What the last thing asked about a file answered: its content, if it
    /// was to read it (E4-6, D82).
    pub attached: Option<Result<Vec<u8>, Rejection>>,
    /// How much the files of each organization may weigh (E4-6, D82).
    pub room_for_files: Option<u64>,
    /// The files attached in the scenario, by name, removed ones too.
    pub files: HashMap<String, (IssueId, AttachmentId)>,
    /// What the last watch request answered (E4-7, D50).
    pub watched: Option<Result<(), Rejection>>,
    /// What the last unwatch request answered (E4-7, D50).
    pub unwatched: Option<Result<(), Rejection>>,
    /// What the last read of issue watchers answered (E4-7, D50).
    pub listed_watchers: Option<Result<Vec<Watcher>, Rejection>>,
    /// What the last issue history query answered (E4-7, D50).
    pub listed_history: Option<Result<HistoryPage, Rejection>>,
    /// The page size of the last read of the history (D50).
    pub history_limit: Option<usize>,
}

impl Default for IssuesWorld {
    fn default() -> Self {
        let ids = QueuedIdGenerator::default();
        let clock = FixedClock::default();
        Self {
            issues: InMemoryIssueRepository::new(),
            access: FakeProjectAccess::default(),
            workflows: FakeWorkflows::new(clock.clone()),
            sprints: FakeSprints::default(),
            sprint_names: HashMap::new(),
            versions: FakeVersions::default(),
            version_names: HashMap::new(),
            released: None,
            closed: None,
            changes_before_delivery: 0,
            events: RecordingEventPublisher::default(),
            clock,
            organization: OrganizationId::new(ids.fresh()),
            ids,
            accounts: HashMap::new(),
            elsewhere: HashMap::new(),
            projects: HashMap::new(),
            created: None,
            listed: None,
            edited: None,
            moved: None,
            rank_before_move: None,
            deleted: None,
            bulk: None,
            events_noted: 0,
            last: None,
            simultaneous: Vec::new(),
            retired: None,
            commented: None,
            listed_comments: None,
            attached: None,
            room_for_files: None,
            files: HashMap::new(),
            watched: None,
            unwatched: None,
            listed_watchers: None,
            listed_history: None,
            history_limit: None,
        }
    }
}

/// The operation that answered last: a creation or a query of the issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastOperation {
    Created,
    Listed,
    Edited,
    Moved,
    Deleted,
    Bulk,
    Commented,
    ListedComments,
    Attached,
    Watched,
    Unwatched,
    ListedWatchers,
    ListedHistory,
}

/// Why creating an issue was refused: the scenarios say «la operación se
/// rechaza porque…» for all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    NotAllowed,
    NotFound,
    NotPrepared,
    WorkflowChanged,
    IssueNotFound,
    AssigneeNotAllowed,
    ChangedMeanwhile,
    RankExhausted,
    /// An epic or a subtask is not ordered in the backlog view (D57).
    NotInPlan,
    StatusNotFound,
    StatusRetiring,
    HasChildren,
    NoIssues,
    TooManyIssues,
    NoChange,
    SprintClosed,
    VersionReleased,
    Violation(IssueViolation),
    Comment(CommentViolation),
    AttachmentNotFound,
    TooManyAttachments,
    OrganizationFull,
    Attachment(AttachmentViolation),
}

impl Rejection {
    /// The reason as the scenarios word it.
    pub fn from_words(words: &str) -> Self {
        use IssueViolation as V;
        match words {
            "no tiene permiso" => Self::NotAllowed,
            "el proyecto no se encuentra" => Self::NotFound,
            "el flujo del proyecto todavía no está preparado" => Self::NotPrepared,
            "el flujo cambió mientras tanto" => Self::WorkflowChanged,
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
            "la tarea no se encuentra" => Self::IssueNotFound,
            "el asignado no puede escribir" => Self::AssigneeNotAllowed,
            "la tarea cambió mientras tanto" => Self::ChangedMeanwhile,
            "el rango está agotado" => Self::RankExhausted,
            "la tarea no se ordena en el backlog" => Self::NotInPlan,
            "el estado no se encuentra" => Self::StatusNotFound,
            "el estado se está retirando" => Self::StatusRetiring,
            "la tarea tiene hijas" => Self::HasChildren,
            "no se ha elegido ninguna tarea" => Self::NoIssues,
            "hay más de 200 tareas" => Self::TooManyIssues,
            "no se pide ningún cambio" => Self::NoChange,
            "una épica no lleva sprint" => Self::Violation(V::EpicWithSprint),
            "una subtarea está en el sprint de su padre" => Self::Violation(V::SubtaskWithSprint),
            "el sprint no se encuentra" => Self::Violation(V::SprintNotFound),
            "el sprint está cerrado" => Self::SprintClosed,
            "una subtarea va en la versión de su padre" => Self::Violation(V::SubtaskWithVersion),
            "la versión no se encuentra" => Self::Violation(V::VersionNotFound),
            "la versión está publicada" => Self::VersionReleased,
            "una tarea no se bloquea a sí misma" => Self::Violation(V::BlockedByItself),
            "las tareas se esperarían en círculo" => Self::Violation(V::BlockedInCircle),
            "la tarea que bloquea no se encuentra" => Self::Violation(V::BlockerNotFound),
            "la bloquean más de 20 tareas" => Self::Violation(V::TooManyBlockers),
            "el comentario está vacío" => Self::Comment(CommentViolation::Empty),
            "el comentario tiene más de 10 000 caracteres" => {
                Self::Comment(CommentViolation::TooLong)
            }
            "una épica no lleva puntos" => Self::Violation(V::EpicWithPoints),
            "el inicio es posterior al vencimiento" => Self::Violation(V::StartAfterDue),
            "la fecha no es válida" => Self::Violation(V::Date(DateViolation::Malformed)),
            "la etiqueta está vacía" => Self::Violation(V::Label(LabelViolation::Empty)),
            "la etiqueta tiene más de 32 caracteres" => {
                Self::Violation(V::Label(LabelViolation::TooLong))
            }
            "hay más de 10 etiquetas" => Self::Violation(V::Label(LabelViolation::TooMany)),
            "la etiqueta está repetida" => Self::Violation(V::Label(LabelViolation::Repeated)),
            "las etiquetas no llevan comas" => {
                Self::Violation(V::Label(LabelViolation::InvalidCharacter))
            }
            other => {
                attachments::reason(other).unwrap_or_else(|| panic!("unknown reason {other:?}"))
            }
        }
    }
}

impl From<ListIssuesError> for Rejection {
    fn from(error: ListIssuesError) -> Self {
        match error {
            ListIssuesError::NotAllowed => Self::NotAllowed,
            ListIssuesError::NotFound => Self::NotFound,
            ListIssuesError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<CreateIssueError> for Rejection {
    fn from(error: CreateIssueError) -> Self {
        match error {
            CreateIssueError::NotAllowed => Self::NotAllowed,
            CreateIssueError::NotFound => Self::NotFound,
            CreateIssueError::NotPrepared => Self::NotPrepared,
            CreateIssueError::WorkflowChanged => Self::WorkflowChanged,
            CreateIssueError::Violation(violation) => Self::Violation(violation),
            CreateIssueError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<EditIssueError> for Rejection {
    fn from(error: EditIssueError) -> Self {
        match error {
            EditIssueError::NotAllowed => Self::NotAllowed,
            EditIssueError::NotFound => Self::NotFound,
            EditIssueError::IssueNotFound => Self::IssueNotFound,
            EditIssueError::AssigneeNotAllowed => Self::AssigneeNotAllowed,
            EditIssueError::Violation(violation) => Self::Violation(violation),
            EditIssueError::ChangedMeanwhile => Self::ChangedMeanwhile,
            EditIssueError::SprintClosed => Self::SprintClosed,
            EditIssueError::VersionReleased => Self::VersionReleased,
            EditIssueError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<DeleteIssueError> for Rejection {
    fn from(error: DeleteIssueError) -> Self {
        match error {
            DeleteIssueError::NotAllowed => Self::NotAllowed,
            DeleteIssueError::NotFound => Self::NotFound,
            DeleteIssueError::IssueNotFound => Self::IssueNotFound,
            DeleteIssueError::HasChildren => Self::HasChildren,
            DeleteIssueError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<BulkError> for Rejection {
    fn from(error: BulkError) -> Self {
        match error {
            BulkError::NotAllowed => Self::NotAllowed,
            BulkError::NotFound => Self::NotFound,
            BulkError::NoIssues => Self::NoIssues,
            BulkError::TooMany => Self::TooManyIssues,
            BulkError::NoChange => Self::NoChange,
            BulkError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<RankIssueError> for Rejection {
    fn from(error: RankIssueError) -> Self {
        match error {
            RankIssueError::NotAllowed => Self::NotAllowed,
            RankIssueError::NotFound => Self::NotFound,
            RankIssueError::IssueNotFound => Self::IssueNotFound,
            RankIssueError::NotInPlan => Self::NotInPlan,
            RankIssueError::ChangedMeanwhile => Self::ChangedMeanwhile,
            RankIssueError::RankExhausted => Self::RankExhausted,
            RankIssueError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<TransitionIssueError> for Rejection {
    fn from(error: TransitionIssueError) -> Self {
        match error {
            TransitionIssueError::NotAllowed => Self::NotAllowed,
            TransitionIssueError::NotFound => Self::NotFound,
            TransitionIssueError::IssueNotFound => Self::IssueNotFound,
            TransitionIssueError::StatusNotFound => Self::StatusNotFound,
            TransitionIssueError::StatusRetiring => Self::StatusRetiring,
            TransitionIssueError::ChangedMeanwhile => Self::ChangedMeanwhile,
            TransitionIssueError::RankExhausted => Self::RankExhausted,
            TransitionIssueError::Storage(error) => panic!("storage failed: {error:?}"),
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
    // `--name` and `--tags` would replace the filter below instead of
    // narrowing it, so they are taken out and applied inside it.
    let mut cli = cucumber::cli::Opts::<_, _, _, cucumber::cli::Empty>::parsed();
    let by_name = cli.re_filter.take();
    let by_tags = cli.tags_filter.take();
    futures::executor::block_on(
        IssuesWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .with_cli(cli)
            // `@pendiente`: scenarios written before the part of the story
            // that makes them pass (BDD, CLAUDE.md); that part removes the tag.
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

impl From<AddCommentError> for Rejection {
    fn from(error: AddCommentError) -> Self {
        match error {
            AddCommentError::NotAllowed => Self::NotAllowed,
            AddCommentError::NotFound => Self::NotFound,
            AddCommentError::IssueNotFound => Self::IssueNotFound,
            AddCommentError::Violation(violation) => Self::Comment(violation),
            AddCommentError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<ListIssueCommentsError> for Rejection {
    fn from(error: ListIssueCommentsError) -> Self {
        match error {
            ListIssueCommentsError::NotAllowed => Self::NotAllowed,
            ListIssueCommentsError::NotFound => Self::NotFound,
            ListIssueCommentsError::IssueNotFound => Self::IssueNotFound,
            ListIssueCommentsError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<WatchIssueError> for Rejection {
    fn from(error: WatchIssueError) -> Self {
        match error {
            WatchIssueError::NotAllowed => Self::NotAllowed,
            WatchIssueError::NotFound => Self::NotFound,
            WatchIssueError::IssueNotFound => Self::IssueNotFound,
            WatchIssueError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<UnwatchIssueError> for Rejection {
    fn from(error: UnwatchIssueError) -> Self {
        match error {
            UnwatchIssueError::NotAllowed => Self::NotAllowed,
            UnwatchIssueError::NotFound => Self::NotFound,
            UnwatchIssueError::IssueNotFound => Self::IssueNotFound,
            UnwatchIssueError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<ListIssueWatchersError> for Rejection {
    fn from(error: ListIssueWatchersError) -> Self {
        match error {
            ListIssueWatchersError::NotAllowed => Self::NotAllowed,
            ListIssueWatchersError::NotFound => Self::NotFound,
            ListIssueWatchersError::IssueNotFound => Self::IssueNotFound,
            ListIssueWatchersError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<ListIssueHistoryError> for Rejection {
    fn from(error: ListIssueHistoryError) -> Self {
        match error {
            ListIssueHistoryError::NotAllowed => Self::NotAllowed,
            ListIssueHistoryError::NotFound => Self::NotFound,
            ListIssueHistoryError::IssueNotFound => Self::IssueNotFound,
            ListIssueHistoryError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}
