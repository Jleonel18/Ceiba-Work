use super::ports::{StorageError, WorkflowRepository};
use crate::domain::{ProjectId, Status};

/// Query use case for the other modules (D40): the status a new issue of a
/// project starts in, the first status of the to-do group in the order of
/// its workflow. The issues module asks it through a port of its own, which
/// the composition root implements with this use case; neither module
/// imports the domain of the other.
///
/// It does not authorize: whoever calls it already did, for the action it
/// is about to do. `None` when the workflow of the project is not prepared
/// yet (D37).
pub struct FindInitialStatus<'a, W> {
    workflows: &'a W,
}

impl<'a, W> FindInitialStatus<'a, W>
where
    W: WorkflowRepository,
{
    pub fn new(workflows: &'a W) -> Self {
        Self { workflows }
    }

    pub async fn execute(&self, project: ProjectId) -> Result<Option<Status>, StorageError> {
        Ok(self
            .workflows
            .find(project)
            .await?
            .map(|workflow| workflow.initial_status().clone()))
    }
}
