use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{self, Refusal};
use super::ports::{
    EventPublisher, PlanningAction, ProjectAccess, SavedSprintClose, SprintRepository, StorageError,
};
use crate::domain::{
    AccountId, OrganizationId, ProjectId, Sprint, SprintId, SprintState, SprintViolation,
};

/// What a member asks when closing a sprint (E6-3, D56): the revision read,
/// and where its unfinished issues go: a planned sprint of the project, or
/// the backlog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SprintClose {
    pub revision: u64,
    pub move_to: Option<SprintId>,
}

/// Why a sprint was not closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseSprintError {
    NotAllowed,
    NotFound,
    SprintNotFound,
    Violation(SprintViolation),
    ChangedMeanwhile,
    /// The sprint chosen for the unfinished issues is not a planned sprint
    /// of the project: of another project, missing, active, closed, or the
    /// one being closed.
    DestinationNotPlanned,
    Storage(StorageError),
}

impl From<StorageError> for CloseSprintError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SprintViolation> for CloseSprintError {
    fn from(violation: SprintViolation) -> Self {
        Self::Violation(violation)
    }
}

/// Closes the active sprint if it is still at the revision the member read
/// (E6-3, D56). Its issues are not touched here: the issues module moves
/// the unfinished ones in reaction to `SprintClosed`.
pub struct CloseSprint<'a, R, A, E, C, G> {
    sprints: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> CloseSprint<'a, R, A, E, C, G>
where
    R: SprintRepository,
    A: ProjectAccess + Sync,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(sprints: &'a R, access: &'a A, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            sprints,
            access,
            events,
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
        close: SprintClose,
    ) -> Result<Sprint, CloseSprintError> {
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
            Err(Refusal::NotAllowed) => return Err(CloseSprintError::NotAllowed),
            Err(Refusal::NotFound) => return Err(CloseSprintError::NotFound),
        }
        let current = self
            .sprints
            .find(sprint_id)
            .await?
            .filter(|sprint| {
                sprint.project_id() == project && sprint.organization_id() == organization
            })
            .ok_or(CloseSprintError::SprintNotFound)?;
        if current.revision() != close.revision {
            return Err(CloseSprintError::ChangedMeanwhile);
        }
        let (sprint, event) =
            current.close(self.ids.generate(), actor, self.clock.now(), close.move_to)?;
        // The destination stays planned until this close is saved: it cannot
        // start while this sprint is active (one active sprint per project,
        // D53), and only an active sprint is closed.
        if let Some(destination) = close.move_to {
            let planned = destination != sprint_id
                && self.sprints.find(destination).await?.is_some_and(|found| {
                    found.project_id() == project
                        && found.organization_id() == organization
                        && found.state() == SprintState::Planned
                });
            if !planned {
                return Err(CloseSprintError::DestinationNotPlanned);
            }
        }
        match self
            .sprints
            .close(sprint, close.revision, event.clone())
            .await?
        {
            SavedSprintClose::Saved(sprint) => {
                // Already stored with the sprint; telling the others is best
                // effort, as in the other modules.
                let _ = self.events.publish(event).await;
                Ok(*sprint)
            }
            SavedSprintClose::ChangedMeanwhile => Err(CloseSprintError::ChangedMeanwhile),
        }
    }
}
