use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, Retirement, SaveOutcome, StatusRetirement, StorageError, WorkflowRepository,
};
use crate::domain::{
    AccountId, Change, ProjectId, RetirementMark, StatusId, Workflow, WorkflowViolation,
};

/// How many times the last step of a removal is tried when another change of
/// the workflow is saved in between (D42). The decision of the issues module
/// is already taken, so trying again is always right.
pub const REMOVAL_ATTEMPTS: usize = 3;

/// How a removal under way ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalOutcome {
    /// The status left the workflow: as it is now.
    Removed(Workflow),
    /// The status had issues: it is back in the workflow (or someone else
    /// already brought it back).
    HadIssues,
    /// The issues module decided for a later mark: this removal was undone
    /// and the status marked again meanwhile. Nothing was touched.
    Superseded,
    /// The status is not retiring with this mark: the removal already ended.
    /// Nothing was asked nor touched.
    NotRetiring(Workflow),
}

/// Why a removal under way did not end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeStatusRemovalError {
    /// The workflow of the project is not prepared: no status can retire.
    NotPrepared,
    /// Other changes of the workflow won [`REMOVAL_ATTEMPTS`] times in a
    /// row. The status stays retiring; trying again finishes it.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ResumeStatusRemovalError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: steps 2 to 4 of removing a status that is already retiring
/// (D42). The issues module decides whether it can be retired for its mark,
/// and the status leaves the workflow or comes back to it. It is safe to run
/// it more than once, and at the same time: the decision is the same for the
/// same mark, one save wins and the others find the removal ended.
///
/// It does not authorize: `ConfigureWorkflow` calls it after authorizing,
/// and the reaction to `StatusRetiring` (`workflow.status-retirement`) with
/// the actor who marked the status, who was authorized then.
pub struct ResumeStatusRemoval<'a, W, R, E, C, G> {
    workflows: &'a W,
    retirement: &'a R,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

/// The last step of a removal, once the issues module decided.
#[derive(Clone, Copy)]
enum LastStep {
    Complete,
    Cancel,
}

impl<'a, W, R, E, C, G> ResumeStatusRemoval<'a, W, R, E, C, G>
where
    W: WorkflowRepository,
    R: StatusRetirement,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        workflows: &'a W,
        retirement: &'a R,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            workflows,
            retirement,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) -> Result<RemovalOutcome, ResumeStatusRemovalError> {
        let workflow = self.find(project).await?;
        if !is_retiring_with(&workflow, status, mark) {
            return Ok(RemovalOutcome::NotRetiring(workflow));
        }
        let step = match self.retirement.retire(project, status, mark).await? {
            Retirement::Retired => LastStep::Complete,
            Retirement::HasIssues => LastStep::Cancel,
            Retirement::Superseded => return Ok(RemovalOutcome::Superseded),
        };
        self.finish(actor, project, status, mark, step, workflow)
            .await
    }

    /// Completes or cancels the removal, reading the workflow again when
    /// another change is saved in between.
    async fn finish(
        &self,
        actor: AccountId,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
        step: LastStep,
        mut workflow: Workflow,
    ) -> Result<RemovalOutcome, ResumeStatusRemovalError> {
        for attempt in 0..REMOVAL_ATTEMPTS {
            if attempt > 0 {
                workflow = self.find(project).await?;
            }
            let change = Change {
                event_id: self.ids.generate(),
                actor,
                now: self.clock.now(),
            };
            let applied = match step {
                LastStep::Complete => workflow.complete_removal(status, mark, change),
                LastStep::Cancel => workflow.cancel_removal(status, mark, change),
            };
            let event = match applied {
                Ok(event) => event,
                Err(WorkflowViolation::NotRetiring) => return Ok(ended(step, workflow, status)),
                // Only `NotRetiring` can refuse either step.
                Err(_) => return Ok(RemovalOutcome::Superseded),
            };
            match self
                .workflows
                .save(&workflow, std::slice::from_ref(&event))
                .await?
            {
                SaveOutcome::Saved => {
                    // Already stored with the change; telling the others is
                    // best effort, as in the other modules.
                    let _ = self.events.publish(event).await;
                    return Ok(match step {
                        LastStep::Complete => RemovalOutcome::Removed(workflow),
                        LastStep::Cancel => RemovalOutcome::HadIssues,
                    });
                }
                SaveOutcome::Stale => continue,
            }
        }
        Err(ResumeStatusRemovalError::Changed)
    }

    async fn find(&self, project: ProjectId) -> Result<Workflow, ResumeStatusRemovalError> {
        self.workflows
            .find(project)
            .await?
            .ok_or(ResumeStatusRemovalError::NotPrepared)
    }
}

fn is_retiring_with(workflow: &Workflow, status: StatusId, mark: RetirementMark) -> bool {
    workflow
        .status(status)
        .is_some_and(|status| status.retiring() == Some(mark))
}

/// Someone else ended the removal before this save. A status removed once is
/// never marked again, so a missing status was removed by this very mark.
fn ended(step: LastStep, workflow: Workflow, status: StatusId) -> RemovalOutcome {
    match step {
        LastStep::Cancel => RemovalOutcome::HadIssues,
        LastStep::Complete if workflow.status(status).is_none() => {
            RemovalOutcome::Removed(workflow)
        }
        // «Retired» is never undone (D42); kept for safety.
        LastStep::Complete => RemovalOutcome::Superseded,
    }
}
