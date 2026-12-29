//! Output ports of the planning module. Adapters implement storage and the
//! project permission bridge.

use std::future::Future;

use crate::domain::{
    AccountId, OrganizationId, ProjectId, Sprint, SprintEvent, SprintId, Version, VersionEvent,
    VersionId,
};

/// Failure of the storage behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What an optimistic sprint edit saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedSprintEdit {
    Saved(Box<Sprint>),
    ChangedMeanwhile,
}

/// What an optimistic sprint start saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedSprintStart {
    Saved(Box<Sprint>),
    ChangedMeanwhile,
    AnotherSprintActive,
}

/// What closing a sprint saved (E6-3, D56).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedSprintClose {
    Saved(Box<Sprint>),
    ChangedMeanwhile,
    /// The sprint chosen for the unfinished issues is not a planned sprint
    /// of the project (any more): nothing was saved.
    DestinationNotPlanned,
}

/// Where sprints and their events live.
pub trait SprintRepository {
    /// Saves a new sprint and its creation event together.
    fn create(
        &self,
        sprint: Sprint,
        event: SprintEvent,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Finds a sprint by identifier, regardless of its project.
    fn find(
        &self,
        sprint: SprintId,
    ) -> impl Future<Output = Result<Option<Sprint>, StorageError>> + Send;

    /// All sprints of a project, ordered by creation time and identifier.
    fn list(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<Sprint>, StorageError>> + Send;

    /// Saves an edit and its event atomically only if the stored revision is
    /// `expected_revision`.
    fn edit(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        event: SprintEvent,
    ) -> impl Future<Output = Result<SavedSprintEdit, StorageError>> + Send;

    /// Saves a start and its event atomically only if the stored revision is
    /// `expected_revision` and, unless `parallel`, no other sprint of the
    /// project is active (E2-6, D86). Two starts in the same project never
    /// run at the same time.
    fn start(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        parallel: bool,
        event: SprintEvent,
    ) -> impl Future<Output = Result<SavedSprintStart, StorageError>> + Send;

    /// Saves a close and its event atomically only if the stored revision is
    /// `expected_revision` and `move_to`, where its unfinished issues go, is
    /// a planned sprint of the project (E6-3, D56). It never runs at the same
    /// time as a start in the project: with parallel sprints (D86), the
    /// destination could start meanwhile.
    fn close(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        move_to: Option<SprintId>,
        event: SprintEvent,
    ) -> impl Future<Output = Result<SavedSprintClose, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event: here, that the
/// subscribers of the log have something new to read (D29).
pub trait EventPublisher {
    fn publish(&self, event: SprintEvent) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// What saving a version did (E7-1, D84).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedVersion {
    Saved(Box<Version>),
    /// Another version of the project has that name, whatever its case.
    NameTaken,
    ChangedMeanwhile,
}

/// Where versions and their events live (E7-1, D84).
pub trait VersionRepository {
    /// Saves a new version and its creation event together, unless its name
    /// is taken in the project ([`crate::domain::VersionName::key`]).
    fn create(
        &self,
        version: Version,
        event: VersionEvent,
    ) -> impl Future<Output = Result<SavedVersion, StorageError>> + Send;

    /// Finds a version by identifier, regardless of its project.
    fn find(
        &self,
        version: VersionId,
    ) -> impl Future<Output = Result<Option<Version>, StorageError>> + Send;

    /// All versions of a project, ordered by creation time and identifier.
    fn list(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<Version>, StorageError>> + Send;

    /// Saves an edit or a release and its event atomically, only if the
    /// stored revision is `expected_revision` and its name is not taken.
    fn save(
        &self,
        version: Version,
        expected_revision: u64,
        event: VersionEvent,
    ) -> impl Future<Output = Result<SavedVersion, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event of a version, as
/// [`EventPublisher`] does with those of a sprint.
pub trait VersionEventPublisher {
    fn publish(&self, event: VersionEvent)
    -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// What a planning action asks projects to authorize.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanningAction {
    View,
    Manage,
}

/// Answer from the projects module's permission check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPermission {
    Allowed,
    NotAllowed,
    NotFound,
}

/// Project permissions are owned by `projects`, so planning asks through
/// this port and the composition root provides the bridge.
pub trait ProjectAccess {
    fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: PlanningAction,
    ) -> impl Future<Output = Result<ProjectPermission, StorageError>> + Send;
}

/// What the admin of a project decided about its planning (E2-6, D86).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanningRules {
    /// Whether a sprint starts while another one is active.
    pub parallel_sprints: bool,
    /// Whether a version is released while it has open issues.
    pub release_with_open_issues: bool,
}

/// The rules of a project are owned by `projects`, so planning asks for
/// them each time and the composition root provides the bridge.
pub trait ProjectRules {
    fn of(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<PlanningRules, StorageError>> + Send;
}

/// The board is owned by `workflow`: whether the one of a project is worked
/// by sprints, or is continuous and none starts (E5-3, D100).
pub trait SprintBoard {
    fn takes_sprints(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// The issues are owned by `issues`: whether a version has any that is not
/// in a status of the done group, which releasing it would move (D84).
pub trait OpenIssues {
    fn in_version(
        &self,
        project: ProjectId,
        version: VersionId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}
