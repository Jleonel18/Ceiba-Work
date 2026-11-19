use super::authorization::{Refusal, authorize};
use super::ports::{ProjectAccess, StorageError, WorkflowAction, WorkflowRepository};
use crate::domain::{AccountId, OrganizationId, ProjectId, Workflow};

/// Why the workflow could not be seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewWorkflowError {
    /// The actor may not see the project.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// The project exists but its workflow is not prepared yet: the
    /// reaction to `ProjectCreated` has not run. Try again in a moment.
    NotPrepared,
    Storage(StorageError),
}

impl From<StorageError> for ViewWorkflowError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<Refusal> for ViewWorkflowError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::NotFound => Self::NotFound,
            Refusal::NotPrepared => Self::NotPrepared,
        }
    }
}

/// Use case: whoever may see a project sees its workflow: its statuses in
/// order, their groups, the default done status and the board (E5-1).
pub struct ViewWorkflow<'a, W, A> {
    workflows: &'a W,
    access: &'a A,
}

impl<'a, W, A> ViewWorkflow<'a, W, A>
where
    W: WorkflowRepository,
    A: ProjectAccess,
{
    pub fn new(workflows: &'a W, access: &'a A) -> Self {
        Self { workflows, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Workflow, ViewWorkflowError> {
        let workflow = authorize(
            self.workflows,
            self.access,
            actor,
            organization,
            project,
            WorkflowAction::View,
        )
        .await??;
        Ok(workflow)
    }
}
