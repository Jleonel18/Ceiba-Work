use super::ports::{StorageError, WorkflowRepository};
use crate::domain::{ProjectId, StatusCategory, StatusId};

/// Query use case for the other modules (E6-3, D56): the statuses of the
/// done group of the workflow of a project, as it is now, the retiring ones
/// too (an issue still in one is finished). The issues module asks it
/// through a port of its own when a sprint is closed, to tell the finished
/// issues from the unfinished ones; the composition root implements that
/// port with this use case.
///
/// It does not authorize: whoever calls it already did. Empty when the
/// workflow of the project is not prepared yet (D37).
pub struct FindDoneStatuses<'a, W> {
    workflows: &'a W,
}

impl<'a, W> FindDoneStatuses<'a, W>
where
    W: WorkflowRepository,
{
    pub fn new(workflows: &'a W) -> Self {
        Self { workflows }
    }

    pub async fn execute(&self, project: ProjectId) -> Result<Vec<StatusId>, StorageError> {
        Ok(self
            .workflows
            .find(project)
            .await?
            .map(|workflow| {
                workflow
                    .statuses()
                    .iter()
                    .filter(|status| status.category() == StatusCategory::Done)
                    .map(|status| status.id())
                    .collect()
            })
            .unwrap_or_default())
    }
}
