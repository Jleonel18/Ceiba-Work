use super::ports::{StorageError, WorkflowRepository};
use crate::domain::{BoardMode, ProjectId};

/// Query use case for the planning module (E5-3, D100): how the board of a
/// project works, which decides whether a sprint may start.
///
/// It does not authorize: whoever calls it already did, for the action it is
/// about to do. `None` when the workflow of the project is not prepared yet.
pub struct FindBoardMode<'a, W> {
    workflows: &'a W,
}

impl<'a, W> FindBoardMode<'a, W>
where
    W: WorkflowRepository,
{
    pub fn new(workflows: &'a W) -> Self {
        Self { workflows }
    }

    pub async fn execute(&self, project: ProjectId) -> Result<Option<BoardMode>, StorageError> {
        Ok(self
            .workflows
            .find(project)
            .await?
            .map(|workflow| workflow.board_mode()))
    }
}
