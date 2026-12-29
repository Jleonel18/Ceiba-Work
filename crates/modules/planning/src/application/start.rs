use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{self, Refusal};
use super::ports::{
    PlanningAction, ProjectAccess, ProjectRules, SavedSprintStart, SprintBoard, SprintRepository,
    StorageError,
};
use crate::domain::{AccountId, OrganizationId, ProjectId, Sprint, SprintId, SprintViolation};

/// The revision of the sprint the member asks to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SprintStart {
    pub revision: u64,
}

/// Why a sprint was not started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartSprintError {
    NotAllowed,
    NotFound,
    SprintNotFound,
    Violation(SprintViolation),
    ChangedMeanwhile,
    AnotherSprintActive,
    /// The board of the project is continuous (E5-3, D100).
    BoardWithoutSprints,
    Storage(StorageError),
}

impl From<StorageError> for StartSprintError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SprintViolation> for StartSprintError {
    fn from(violation: SprintViolation) -> Self {
        Self::Violation(violation)
    }
}

/// Starts a planned sprint if it is still at the revision the member read,
/// the board of the project takes sprints and, unless the rules of the
/// project allow several, no other is active.
pub struct StartSprint<'a, R, A, P, B, C, G> {
    sprints: &'a R,
    access: &'a A,
    rules: &'a P,
    board: &'a B,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, P, B, C, G> StartSprint<'a, R, A, P, B, C, G>
where
    R: SprintRepository,
    A: ProjectAccess + Sync,
    P: ProjectRules + Sync,
    B: SprintBoard + Sync,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        sprints: &'a R,
        access: &'a A,
        rules: &'a P,
        board: &'a B,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            sprints,
            access,
            rules,
            board,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        sprint_id: SprintId,
        start: SprintStart,
    ) -> Result<Sprint, StartSprintError> {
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
            Err(Refusal::NotAllowed) => return Err(StartSprintError::NotAllowed),
            Err(Refusal::NotFound) => return Err(StartSprintError::NotFound),
        }
        let current = self
            .sprints
            .find(sprint_id)
            .await?
            .filter(|sprint| {
                sprint.project_id() == project && sprint.organization_id() == organization
            })
            .ok_or(StartSprintError::SprintNotFound)?;
        if current.revision() != start.revision {
            return Err(StartSprintError::ChangedMeanwhile);
        }
        let (sprint, event) = current.start(self.ids.generate(), actor, self.clock.now())?;
        if !self.board.takes_sprints(project).await? {
            return Err(StartSprintError::BoardWithoutSprints);
        }
        let parallel = self.rules.of(project).await?.parallel_sprints;
        match self
            .sprints
            .start(sprint, start.revision, parallel, event)
            .await?
        {
            SavedSprintStart::Saved(sprint) => Ok(*sprint),
            SavedSprintStart::ChangedMeanwhile => Err(StartSprintError::ChangedMeanwhile),
            SavedSprintStart::AnotherSprintActive => Err(StartSprintError::AnotherSprintActive),
        }
    }
}
