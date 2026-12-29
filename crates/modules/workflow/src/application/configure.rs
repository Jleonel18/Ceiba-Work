use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{Refusal, authorize};
use super::ports::{
    ActiveSprints, EventPublisher, ProjectAccess, Retirement, SaveOutcome, StatusRetirement,
    StorageError, WorkflowAction, WorkflowRepository,
};
use super::removal::{RemovalOutcome, ResumeStatusRemoval, ResumeStatusRemovalError};
use crate::domain::{
    AccountId, BoardMode, Change, ColumnLayout, OrganizationId, ProjectId, RetirementMark,
    StatusCategory, StatusId, Workflow, WorkflowEvent, WorkflowViolation,
};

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
    /// Every column of the board, from left to right (E5-5).
    ConfigureColumns {
        /// The columns the change was made from: if they are others by now,
        /// nothing is saved.
        from: Vec<ColumnLayout>,
        columns: Vec<ColumnLayout>,
    },
    RemoveStatus {
        status: StatusId,
    },
    SetDefaultDone {
        status: StatusId,
    },
    /// By sprints or continuous (E5-3).
    SetBoardMode {
        mode: BoardMode,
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
    /// The status to remove has issues: move them first (E4-3, D40). It is
    /// back in the workflow (D42).
    StatusHasIssues,
    /// The board cannot be continuous while a sprint is active: close it
    /// first (E5-3, D100).
    SprintActive,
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
/// renames, regroups, reorders or removes statuses, chooses the default done
/// status, groups the statuses into the columns of the board (E5-5) or
/// chooses whether the board works by sprints (E5-3).
/// Returns the workflow as it was saved.
///
/// Removing a status has three steps (D42): it is saved as retiring, the
/// issues module decides whether it can go, and it leaves the workflow or
/// comes back. Removing a status that is already retiring resumes a removal
/// left halfway with its mark.
pub struct ConfigureWorkflow<'a, W, A, R, S, E, C, G> {
    workflows: &'a W,
    access: &'a A,
    retirement: &'a R,
    sprints: &'a S,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, W, A, R, S, E, C, G> ConfigureWorkflow<'a, W, A, R, S, E, C, G>
where
    W: WorkflowRepository,
    A: ProjectAccess,
    R: StatusRetirement,
    S: ActiveSprints,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        workflows: &'a W,
        access: &'a A,
        retirement: &'a R,
        sprints: &'a S,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            workflows,
            access,
            retirement,
            sprints,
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
        if let WorkflowChange::RemoveStatus { status } = change {
            return self.remove(actor, project, workflow, status).await;
        }
        let context = self.change(actor);
        let event = match change {
            // Handled above, without a context of its own.
            WorkflowChange::RemoveStatus { .. } => {
                return Err(WorkflowViolation::NotRetiring.into());
            }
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
            WorkflowChange::ConfigureColumns { from, columns } => {
                if !workflow.has_columns(&from) {
                    return Err(ConfigureWorkflowError::Changed);
                }
                workflow.configure_columns(&columns, context)
            }
            WorkflowChange::SetDefaultDone { status } => workflow.set_default_done(status, context),
            WorkflowChange::SetBoardMode { mode } => {
                // Asking for the mode it has is answered by the workflow,
                // whatever the sprints; nothing is saved until they allow it.
                let changed = workflow.set_board_mode(mode, context);
                if changed.is_ok()
                    && mode == BoardMode::Kanban
                    && self.sprints.any_active(project).await?
                {
                    return Err(ConfigureWorkflowError::SprintActive);
                }
                changed
            }
        }?;
        self.save(&workflow, event).await?;
        Ok(workflow)
    }

    /// Marks the status as retiring, unless it already is (then this
    /// resumes that removal), and lets [`ResumeStatusRemoval`] end it.
    async fn remove(
        &self,
        actor: AccountId,
        project: ProjectId,
        mut workflow: Workflow,
        status: StatusId,
    ) -> Result<Workflow, ConfigureWorkflowError> {
        let current = workflow
            .status(status)
            .ok_or(WorkflowViolation::StatusNotFound)?
            .retiring();
        let mark = match current {
            Some(mark) => mark,
            None => {
                let event = workflow.begin_removal(status, self.change(actor))?;
                self.save(&workflow, event).await?;
                retiring_mark(&workflow, status)?
            }
        };
        let resumed = ResumeStatusRemoval::new(
            self.workflows,
            self.retirement,
            self.events,
            self.clock,
            self.ids,
        )
        .execute(actor, project, status, mark)
        .await;
        match resumed {
            Ok(RemovalOutcome::Removed(workflow)) => Ok(workflow),
            Ok(RemovalOutcome::HadIssues) => Err(ConfigureWorkflowError::StatusHasIssues),
            // Someone else ended this removal between the mark and now.
            Ok(RemovalOutcome::NotRetiring(workflow)) if workflow.status(status).is_none() => {
                Ok(workflow)
            }
            // The status is there but no longer retiring with this mark:
            // the reaction to `StatusRetiring` may have ended this removal
            // first (hallazgo de la revisión del PR #42). Issues answers the
            // same for the same mark, so it tells which way it ended.
            Ok(RemovalOutcome::NotRetiring(_)) => {
                match self.retirement.retire(project, status, mark).await? {
                    Retirement::HasIssues => Err(ConfigureWorkflowError::StatusHasIssues),
                    Retirement::Retired | Retirement::Superseded => {
                        Err(ConfigureWorkflowError::Changed)
                    }
                }
            }
            Ok(RemovalOutcome::Superseded) => Err(ConfigureWorkflowError::Changed),
            Err(ResumeStatusRemovalError::Changed) => Err(ConfigureWorkflowError::Changed),
            Err(ResumeStatusRemovalError::NotPrepared) => Err(ConfigureWorkflowError::NotPrepared),
            Err(ResumeStatusRemovalError::Storage(error)) => Err(error.into()),
        }
    }

    fn change(&self, actor: AccountId) -> Change {
        Change {
            event_id: self.ids.generate(),
            actor,
            now: self.clock.now(),
        }
    }

    /// Saves a change of the workflow; another change saved meanwhile wins.
    async fn save(
        &self,
        workflow: &Workflow,
        event: WorkflowEvent,
    ) -> Result<(), ConfigureWorkflowError> {
        match self
            .workflows
            .save(workflow, std::slice::from_ref(&event))
            .await?
        {
            SaveOutcome::Saved => {
                // Already stored with the change; telling the others is best
                // effort, as in the other modules.
                let _ = self.events.publish(event).await;
                Ok(())
            }
            SaveOutcome::Stale => Err(ConfigureWorkflowError::Changed),
        }
    }
}

fn retiring_mark(
    workflow: &Workflow,
    status: StatusId,
) -> Result<RetirementMark, ConfigureWorkflowError> {
    workflow
        .status(status)
        .and_then(|status| status.retiring())
        .ok_or(ConfigureWorkflowError::Violation(
            WorkflowViolation::NotRetiring,
        ))
}
