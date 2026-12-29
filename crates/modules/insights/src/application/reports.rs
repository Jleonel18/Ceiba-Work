use super::ports::{ProjectAccess, ProjectLog, ProjectPermission, StorageError};
use crate::domain::{AccountId, OrganizationId, ProjectId, Reports, SprintId, SprintNotStarted};

/// Why the reports of a project were not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewReportsError {
    /// The actor may no longer work in the organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
    /// The sprint asked for has not started, or is not of the project.
    SprintNotFound,
    Storage(StorageError),
}

impl From<StorageError> for ViewReportsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SprintNotStarted> for ViewReportsError {
    fn from(_: SprintNotStarted) -> Self {
        Self::SprintNotFound
    }
}

/// Query use case: whoever may see a project sees how it is going (E10-1,
/// D97).
pub struct ViewReports<'a, L, A> {
    log: &'a L,
    access: &'a A,
}

impl<'a, L, A> ViewReports<'a, L, A>
where
    L: ProjectLog,
    A: ProjectAccess,
{
    pub fn new(log: &'a L, access: &'a A) -> Self {
        Self { log, access }
    }

    /// `sprint` is the one whose burndown is wanted; see
    /// [`Reports::from_changes`].
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        sprint: Option<SprintId>,
    ) -> Result<Reports, ViewReportsError> {
        match self.access.may_view(actor, organization, project).await? {
            ProjectPermission::Allowed => {}
            ProjectPermission::NotAllowed => return Err(ViewReportsError::NotAllowed),
            ProjectPermission::NotFound => return Err(ViewReportsError::NotFound),
        }
        Ok(Reports::from_changes(
            self.log.changes(project).await?,
            sprint,
        )?)
    }
}
