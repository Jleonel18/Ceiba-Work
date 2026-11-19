//! Output ports of the issues module: traits the use cases depend on.
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production, and the composition root bridges [`ProjectAccess`] to the
//! projects module and [`InitialStatus`] to the workflow module.
//!
//! I/O ports are asynchronous, declared as `fn -> impl Future + Send` like
//! in the other modules. The clock and the identifier generator are ports
//! too, but they are shared by every module, so their traits live in the
//! kernel.

use std::future::Future;

use crate::domain::{
    AccountId, Issue, IssueDraft, IssueEvent, IssueId, OrganizationId, ProjectId, ProjectKey,
    Status,
};

/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// Where the issues live.
pub trait IssueRepository {
    /// Stores a new issue with the next number of its project, and the
    /// event it emits, in one transaction (D40): takes the number from the
    /// counter of the project (creating it with the first issue), numbers
    /// the draft with [`IssueDraft::numbered`], and stores the issue, the
    /// advanced counter and the event. Either all three are stored or none,
    /// so a failed creation spends no number; of two creations at the same
    /// time in the same project, each gets its own number. The counter only
    /// grows: a number is never given twice. A draft whose identifier is
    /// already stored is an error, and nothing is stored.
    fn create(
        &self,
        draft: IssueDraft,
    ) -> impl Future<Output = Result<(Issue, IssueEvent), StorageError>> + Send;

    /// The issue with that identifier, whatever its project.
    fn find(
        &self,
        issue: IssueId,
    ) -> impl Future<Output = Result<Option<Issue>, StorageError>> + Send;
}

/// What an issue lets an account do, as the projects module decides it
/// from its table of permissions (D26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueAction {
    /// Create, edit and move issues: `ProjectAction::WriteIssues`.
    Write,
}

/// The answer of the projects module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectPermission {
    /// The account may; this is the current key of the project, for the
    /// keys of its issues.
    Allowed { key: ProjectKey },
    /// The account may not work in the organization, or its role in the
    /// project does not allow the action.
    NotAllowed,
    /// No project of the organization has that identifier, or the account
    /// is not a member of it: the same answer, so nobody learns which
    /// projects exist (E2-2).
    NotFound,
}

/// Whether an account may do something in a project, and the key of the
/// project. Projects belong to the projects module, so this module asks it
/// through this port; the composition root implements it with
/// `CheckProjectPermission` (D26).
///
/// The answer is true when it is asked; the save that follows does not ask
/// again. An issue created just before the actor lost the role is saved, as
/// one created an instant earlier would have been (D37, D40).
pub trait ProjectAccess {
    fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: IssueAction,
    ) -> impl Future<Output = Result<ProjectPermission, StorageError>> + Send;
}

/// The status a new issue of a project starts in: the first status of the
/// to-do group of its workflow, in the order of the workflow (D37, D40).
/// Statuses belong to the workflow module, so this module asks it through
/// this port; the composition root implements it with a query of that
/// module.
pub trait InitialStatus {
    /// `None` when the workflow of the project is not prepared yet: it is
    /// prepared in reaction to `ProjectCreated`, an instant after the
    /// project is created.
    fn of(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Option<Status>, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event: other modules,
/// automation, real time and plugins.
pub trait EventPublisher {
    fn publish(&self, event: IssueEvent) -> impl Future<Output = Result<(), StorageError>> + Send;
}
