use super::ports::{SprintRepository, StorageError};
use crate::domain::{ProjectId, Sprint, SprintId};

/// Query use case for the other modules (E6-2, D55): a sprint of a project,
/// as it is now. The issues module asks it through a port of its own before
/// an issue goes to a sprint, which the composition root implements with
/// this use case; neither module imports the domain of the other.
///
/// It does not authorize: whoever calls it already did, for the action it
/// is about to do. `None` when no sprint of the project has that
/// identifier: one of another project is not found either.
pub struct FindSprint<'a, R> {
    sprints: &'a R,
}

impl<'a, R> FindSprint<'a, R>
where
    R: SprintRepository,
{
    pub fn new(sprints: &'a R) -> Self {
        Self { sprints }
    }

    pub async fn execute(
        &self,
        project: ProjectId,
        sprint: SprintId,
    ) -> Result<Option<Sprint>, StorageError> {
        Ok(self
            .sprints
            .find(sprint)
            .await?
            .filter(|sprint| sprint.project_id() == project))
    }
}
