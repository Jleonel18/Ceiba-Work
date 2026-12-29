//! Output ports of the insights module.

use std::future::Future;

use ceiba_kernel::Id;

use crate::domain::{AccountId, Activity, OrganizationId, ProjectChange, ProjectId};

/// Failure of the storage behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// Answer from the projects module's permission check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPermission {
    Allowed,
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
}

/// Project permissions are owned by `projects`, so insights asks through
/// this port. Everything here is seeing the project, so it asks nothing
/// else.
pub trait ProjectAccess {
    fn may_view(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<ProjectPermission, StorageError>> + Send;
}

/// What the modules left written about a project (D96). It is only read:
/// each module writes its own events, with the change they tell.
pub trait ProjectLog {
    /// The newest `limit` entries of the activity, the newest first, or
    /// those older than the entry `after`. Two of the same instant go by
    /// their identifier. A cursor that is not an entry of this project
    /// gives nothing.
    ///
    /// Of an issue that was deleted, only its deletion is there.
    fn activity(
        &self,
        project: ProjectId,
        after: Option<Id>,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Activity>, StorageError>> + Send;

    /// Every change of the project the reports count (D97), the oldest
    /// first. Two of the same instant go by their identifier.
    fn changes(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<ProjectChange>, StorageError>> + Send;
}
