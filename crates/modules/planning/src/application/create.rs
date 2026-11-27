use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{self, Refusal};
use super::ports::{PlanningAction, ProjectAccess, SprintRepository, StorageError};
use crate::domain::{
    AccountId, OrganizationId, ProjectId, Sprint, SprintAttributes, SprintCreation, SprintId,
    SprintViolation,
};

/// What a member asks to create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintDraft {
    pub name: String,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// Why a sprint was not created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateSprintError {
    NotAllowed,
    NotFound,
    Violation(SprintViolation),
    Storage(StorageError),
}

impl From<StorageError> for CreateSprintError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SprintViolation> for CreateSprintError {
    fn from(violation: SprintViolation) -> Self {
        Self::Violation(violation)
    }
}

/// Creates a planned sprint after checking the project permission.
pub struct CreateSprint<'a, R, A, C, G> {
    sprints: &'a R,
    access: &'a A,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, C, G> CreateSprint<'a, R, A, C, G>
where
    R: SprintRepository,
    A: ProjectAccess + Sync,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(sprints: &'a R, access: &'a A, clock: &'a C, ids: &'a G) -> Self {
        Self {
            sprints,
            access,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        draft: SprintDraft,
    ) -> Result<Sprint, CreateSprintError> {
        match authorization::authorize(
            self.access,
            actor,
            organization,
            project,
            PlanningAction::Manage,
        )
        .await?
        {
            Ok(()) => {}
            Err(Refusal::NotAllowed) => return Err(CreateSprintError::NotAllowed),
            Err(Refusal::NotFound) => return Err(CreateSprintError::NotFound),
        }
        let now = self.clock.now();
        let (sprint, event) = Sprint::create(
            SprintId::new(self.ids.generate()),
            organization,
            project,
            SprintAttributes {
                name: &draft.name,
                goal: draft.goal.as_deref(),
                start_date: draft.start_date.as_deref(),
                end_date: draft.end_date.as_deref(),
            },
            SprintCreation {
                event_id: self.ids.generate(),
                actor,
                now,
            },
        )?;
        self.sprints.create(sprint.clone(), event).await?;
        Ok(sprint)
    }
}
