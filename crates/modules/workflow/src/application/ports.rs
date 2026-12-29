//! Output ports of the workflow module: traits the use cases depend on.
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production, and the composition root bridges [`ProjectAccess`] to the
//! projects module.
//!
//! I/O ports are asynchronous, declared as `fn -> impl Future + Send` like
//! in the other modules. The clock and the identifier generator are ports
//! too, but they are shared by every module, so their traits live in the
//! kernel.

use std::future::Future;

use crate::domain::{
    AccountId, OrganizationId, ProjectId, RetirementMark, StatusId, Workflow, WorkflowEvent,
};

/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What happened when trying to save the workflow of a new project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveNewOutcome {
    Saved,
    /// The project already has a workflow: nothing was saved. Preparing it
    /// again is a repeated delivery of `ProjectCreated`, not an error.
    AlreadyExists,
}

/// What happened when trying to save a change of a workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    /// The workflow changed since it was read: nothing was saved.
    Stale,
}

/// Where the workflows live.
pub trait WorkflowRepository {
    /// Saves the workflow of a new project and its events, in one
    /// transaction. If the project already has one, nothing is stored and
    /// the answer is [`SaveNewOutcome::AlreadyExists`]; of two saves at the
    /// same time for the same project, exactly one is
    /// [`SaveNewOutcome::Saved`].
    fn save_new(
        &self,
        workflow: &Workflow,
        events: &[WorkflowEvent],
    ) -> impl Future<Output = Result<SaveNewOutcome, StorageError>> + Send;

    /// The workflow of the project, if it was prepared.
    fn find(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Option<Workflow>, StorageError>> + Send;

    /// Saves a change of a workflow that is already stored, with its events,
    /// in one transaction: its statuses, their order, the default done
    /// status, the revision and the update instant.
    ///
    /// Optimistic locking: it is only saved when the stored workflow is
    /// exactly one revision behind `workflow`; otherwise the answer is
    /// [`SaveOutcome::Stale`] and nothing is stored. The check and the save
    /// are one atomic operation: of two saves of the same revision at the
    /// same time, exactly one gets [`SaveOutcome::Saved`].
    fn save(
        &self,
        workflow: &Workflow,
        events: &[WorkflowEvent],
    ) -> impl Future<Output = Result<SaveOutcome, StorageError>> + Send;
}

/// What the workflow lets an account do, as the projects module decides it
/// from its table of permissions (D26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowAction {
    /// See the statuses and the board: `ProjectAction::ViewProject`.
    View,
    /// Change the statuses: `ProjectAction::ConfigureProject`.
    Configure,
}

/// The answer of the projects module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPermission {
    Allowed,
    /// The account may not work in the organization, or its role in the
    /// project does not allow the action.
    NotAllowed,
    /// No project of the organization has that identifier, or the account
    /// is not a member of it: the same answer, so nobody learns which
    /// projects exist (E2-2).
    NotFound,
}

/// Whether an account may do something in a project. Projects belong to the
/// projects module, so this module asks it through this port; the
/// composition root implements it with `CheckProjectPermission` (D26).
///
/// The answer is true when it is asked; the save that follows does not ask
/// again. A change authorized just before the actor lost the role is saved,
/// as a change made an instant earlier would have been (D37).
pub trait ProjectAccess {
    fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: WorkflowAction,
    ) -> impl Future<Output = Result<ProjectPermission, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event: other modules,
/// automation, real time and plugins.
pub trait EventPublisher {
    fn publish(
        &self,
        event: WorkflowEvent,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Whether a project has any active sprint, which keeps its board by sprints
/// (E5-3, D100). Sprints belong to the planning module, so this module asks
/// it through this port; the composition root implements it with that
/// module's query. A sprint that starts between the answer and the save is
/// not undone: the continuous board shows its issues like the others.
pub trait ActiveSprints {
    fn any_active(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// The decision of the issues module when asked to retire a status for a
/// mark (D42). It decides once per mark: asking again with the same mark
/// answers the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retirement {
    /// No issue of the project that is seen was in the status: none will go
    /// into it any more. The status can be removed.
    Retired,
    /// Some issue of the project that is seen is in the status: the status
    /// goes back to the workflow.
    HasIssues,
    /// The issues module already decided for a later mark of the status:
    /// this one belongs to a removal that was undone meanwhile.
    Superseded,
}

/// Whether a status may be removed because no issue is in it, and the
/// guarantee that none goes into it after (D42). Issues belong to the issues
/// module, so this module asks it through this port; the composition root
/// implements it with that module's use case. It counts the issues and
/// decides in one atomic operation.
pub trait StatusRetirement {
    fn retire(
        &self,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) -> impl Future<Output = Result<Retirement, StorageError>> + Send;
}
