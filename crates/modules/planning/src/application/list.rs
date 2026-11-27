use super::authorization::{self, Refusal};
use super::ports::{PlanningAction, ProjectAccess, SprintRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, ProjectId, Sprint, SprintState};

/// Why a sprint list could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListSprintsError {
    NotAllowed,
    NotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListSprintsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Lists visible sprints of a project.
pub struct ListSprints<'a, R, A> {
    sprints: &'a R,
    access: &'a A,
}

impl<'a, R, A> ListSprints<'a, R, A>
where
    R: SprintRepository,
    A: ProjectAccess + Sync,
{
    pub fn new(sprints: &'a R, access: &'a A) -> Self {
        Self { sprints, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Vec<Sprint>, ListSprintsError> {
        match authorization::authorize(
            self.access,
            actor,
            organization,
            project,
            PlanningAction::View,
        )
        .await?
        {
            Ok(()) => {}
            Err(Refusal::NotAllowed) => return Err(ListSprintsError::NotAllowed),
            Err(Refusal::NotFound) => return Err(ListSprintsError::NotFound),
        }
        let mut sprints: Vec<_> = self
            .sprints
            .list(project)
            .await?
            .into_iter()
            .filter(|sprint| {
                sprint.organization_id() == organization
                    && matches!(sprint.state(), SprintState::Planned | SprintState::Active)
            })
            .collect();
        sprints.sort_by_key(|sprint| (sprint.created_at(), sprint.id()));
        Ok(sprints)
    }
}
