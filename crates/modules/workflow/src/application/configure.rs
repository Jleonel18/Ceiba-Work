use std::time::Duration;

use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{Refusal, authorize};
use super::ports::{
    EventPublisher, ProjectAccess, Retirement, RetirementReservation, SaveOutcome,
    StatusRetirement, StorageError, WorkflowAction, WorkflowRepository,
};
use crate::domain::{
    AccountId, Change, OrganizationId, ProjectId, StatusCategory, StatusId, Workflow,
    WorkflowViolation,
};

/// How much of the reservation must be left to start saving the removal of
/// a status. The adapters roll back a save not committed within 10 seconds,
/// so a removal is always committed while its reservation holds (D41).
pub const REMOVAL_SAVE_MARGIN: Duration = Duration::from_secs(30);

/// A change of the workflow an admin of the project asks for (E5-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowChange {
    AddStatus {
        name: String,
        category: StatusCategory,
    },
    RenameStatus {
        status: StatusId,
        name: String,
    },
    ChangeCategory {
        status: StatusId,
        category: StatusCategory,
    },
    /// Every status, in the new order.
    Reorder {
        order: Vec<StatusId>,
    },
    RemoveStatus {
        status: StatusId,
    },
    SetDefaultDone {
        status: StatusId,
    },
}

/// Why the workflow was not changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigureWorkflowError {
    /// The actor may not configure the project: only its admins may
    /// (`ConfigureProject`).
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// The workflow of the project is not prepared yet.
    NotPrepared,
    /// The change breaks a rule of the workflow.
    Violation(WorkflowViolation),
    /// The status to remove has issues: move them first (E4-3, D40).
    StatusHasIssues,
    /// The workflow changed since it was read: read it again and decide
    /// again.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ConfigureWorkflowError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for ConfigureWorkflowError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
            Refusal::NotPrepared => Self::NotPrepared,
        }
    }
}

impl From<WorkflowViolation> for ConfigureWorkflowError {
    fn from(violation: WorkflowViolation) -> Self {
        Self::Violation(violation)
    }
}

/// Use case: an admin of the project changes its workflow (E5-1): adds,
/// renames, regroups, reorders or removes statuses, or chooses the default
/// done status. Returns the workflow as it was saved.
pub struct ConfigureWorkflow<'a, W, A, R, E, C, G> {
    workflows: &'a W,
    access: &'a A,
    retirement: &'a R,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, W, A, R, E, C, G> ConfigureWorkflow<'a, W, A, R, E, C, G>
where
    W: WorkflowRepository,
    A: ProjectAccess,
    R: StatusRetirement,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        workflows: &'a W,
        access: &'a A,
        retirement: &'a R,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            workflows,
            access,
            retirement,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        change: WorkflowChange,
    ) -> Result<Workflow, ConfigureWorkflowError> {
        let mut workflow = authorize(
            self.workflows,
            self.access,
            actor,
            organization,
            project,
            WorkflowAction::Configure,
        )
        .await??;
        let context = Change {
            event_id: self.ids.generate(),
            actor,
            now: self.clock.now(),
        };
        let removing = match &change {
            WorkflowChange::RemoveStatus { status } => Some(*status),
            _ => None,
        };
        let event = match change {
            WorkflowChange::AddStatus { name, category } => {
                workflow.add_status(StatusId::new(self.ids.generate()), &name, category, context)
            }
            WorkflowChange::RenameStatus { status, name } => {
                workflow.rename_status(status, &name, context)
            }
            WorkflowChange::ChangeCategory { status, category } => {
                workflow.change_category(status, category, context)
            }
            WorkflowChange::Reorder { order } => workflow.reorder(&order, context),
            WorkflowChange::RemoveStatus { status } => workflow.remove_status(status, context),
            WorkflowChange::SetDefaultDone { status } => workflow.set_default_done(status, context),
        }?;
        // Removing a status: after the permission and the rules of the
        // domain, the issues module reserves it if it has no issues (D41).
        let reservation = match removing {
            Some(status) => Some(self.reserve(project, status).await?),
            None => None,
        };
        // A failed save releases nothing: it may have reached the database,
        // and releasing a status that was removed would let issues into it.
        // The reservation expires on its own.
        let saved = self
            .workflows
            .save(&workflow, std::slice::from_ref(&event))
            .await?;
        match saved {
            SaveOutcome::Saved => {
                // Already stored with the change; telling the others is best
                // effort, as in the other modules.
                let _ = self.events.publish(event).await;
                Ok(workflow)
            }
            SaveOutcome::Stale => {
                if let (Some(status), Some(reservation)) = (removing, reservation) {
                    self.retirement
                        .release(project, status, reservation.id)
                        .await?;
                }
                Err(ConfigureWorkflowError::Changed)
            }
        }
    }

    /// Reserves the status to remove, and checks that enough of the
    /// reservation is left to save the removal while it holds.
    async fn reserve(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<RetirementReservation, ConfigureWorkflowError> {
        let reservation = match self.retirement.reserve(project, status).await? {
            Retirement::Reserved(reservation) => reservation,
            Retirement::HasIssues => return Err(ConfigureWorkflowError::StatusHasIssues),
            Retirement::Changed => return Err(ConfigureWorkflowError::Changed),
        };
        let latest_start = self.clock.now().saturating_add(REMOVAL_SAVE_MARGIN);
        if latest_start > reservation.until {
            self.retirement
                .release(project, status, reservation.id)
                .await?;
            return Err(ConfigureWorkflowError::Changed);
        }
        Ok(reservation)
    }
}
