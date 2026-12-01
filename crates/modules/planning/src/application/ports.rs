//! Output ports of the planning module. Adapters implement storage and the
//! project permission bridge.

use std::future::Future;

use crate::domain::{AccountId, OrganizationId, ProjectId, Sprint, SprintEvent, SprintId};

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
    /// `expected_revision` and no other sprint of the project is active.
    fn start(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        event: SprintEvent,
    ) -> impl Future<Output = Result<SavedSprintStart, StorageError>> + Send;

    /// Saves a close and its event atomically only if the stored revision is
    /// `expected_revision` (E6-3, D56).
    fn close(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        event: SprintEvent,
    ) -> impl Future<Output = Result<SavedSprintClose, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event: here, that the
/// subscribers of the log have something new to read (D29).
pub trait EventPublisher {
    fn publish(&self, event: SprintEvent) -> impl Future<Output = Result<(), StorageError>> + Send;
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
