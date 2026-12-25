//! Output ports of the search module. The composition root bridges them to
//! the modules that own what is searched.

use std::future::Future;

use crate::domain::{AccountId, OrganizationId, ProjectId, Searchable};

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
