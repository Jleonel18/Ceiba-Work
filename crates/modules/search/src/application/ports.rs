//! Output ports of the search module. The composition root bridges them to
//! the modules that own what is searched.

use std::future::Future;

use crate::domain::{
    AccountId, FilterEvent, FilterId, OrganizationId, ProjectId, SavedFilter, Searchable,
};

/// Failure of the storage behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What a search action asks projects to authorize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SearchAction {
    /// Searching, listing filters and saving private ones.
    View,
    /// Saving or editing a filter as shared.
    Share,
    /// Deleting a shared filter of someone else.
    ManageShared,
    Export,
    Import,
    /// Creating the statuses an import does not find.
    CreateStatuses,
}

/// Answer from the projects module's permission check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPermission {
    Allowed,
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
}

/// Project permissions are owned by `projects`, so search asks through this
/// port.
pub trait ProjectAccess {
    fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: SearchAction,
    ) -> impl Future<Output = Result<ProjectPermission, StorageError>> + Send;
}

/// The issues of a project and the names a query may compare with, which
/// other modules own.
pub trait SearchableIssues {
    fn read(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Searchable, StorageError>> + Send;
}

/// What saving or editing a filter did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterSave {
    Saved(Box<SavedFilter>),
    /// Its owner already has as many as may be kept in the project.
    TooMany,
    ChangedMeanwhile,
}

/// Where the saved filters and their events live (E8-2).
pub trait SavedFilterRepository {
    /// Saves a new filter and its event together, unless its owner already
    /// has [`crate::domain::MAX_FILTERS_PER_OWNER`] in the project. Two saves
    /// at once do not pass the limit.
    fn create(
        &self,
        filter: SavedFilter,
        event: FilterEvent,
    ) -> impl Future<Output = Result<FilterSave, StorageError>> + Send;

    /// Finds a filter by identifier, whoever's and of whatever project.
    fn find(
        &self,
        filter: FilterId,
    ) -> impl Future<Output = Result<Option<SavedFilter>, StorageError>> + Send;

    /// The filters of the project that `viewer` owns or that are shared, in
    /// no particular order.
    fn list(
        &self,
        project: ProjectId,
        viewer: AccountId,
    ) -> impl Future<Output = Result<Vec<SavedFilter>, StorageError>> + Send;

    /// Saves an edit and its event atomically, only if the stored revision is
    /// `expected_revision`.
    fn save(
        &self,
        filter: SavedFilter,
        expected_revision: u64,
        event: FilterEvent,
    ) -> impl Future<Output = Result<FilterSave, StorageError>> + Send;

    /// Deletes a filter and stores its event, only if it is still at
    /// `expected_revision`: who may delete it was decided on what was read.
    /// Answers whether it did.
    fn delete(
        &self,
        filter: FilterId,
        expected_revision: u64,
        event: FilterEvent,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event of a filter.
pub trait FilterEventPublisher {
    fn publish(&self, event: FilterEvent) -> impl Future<Output = Result<(), StorageError>> + Send;
}
