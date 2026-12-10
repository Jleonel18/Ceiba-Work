use super::ports::{StorageError, WorkflowRepository};
use crate::domain::{ProjectId, Status, StatusId};

/// Query use case for the other modules (E4-3, D47): a status of the
/// workflow of a project, as it is now, with whether it is being removed
/// (D42). The issues module asks it through a port of its own before moving
/// an issue, which the composition root implements with this use case;
/// neither module imports the domain of the other.
///
/// It does not authorize: whoever calls it already did, for the action it
/// is about to do. `None` when the workflow of the project has no status
/// with that identifier, or is not prepared yet (D37).
pub struct FindStatus<'a, W> {
    workflows: &'a W,
}

impl<'a, W> FindStatus<'a, W>
where
    W: WorkflowRepository,
{
    pub fn new(workflows: &'a W) -> Self {
        Self { workflows }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<Option<Status>, StorageError> {
        Ok(self
            .workflows
            .find(project)
            .await?
            .and_then(|workflow| workflow.status(status).cloned()))
    }
}
