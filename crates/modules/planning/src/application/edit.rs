use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::{self, Refusal};
use super::ports::{
    PlanningAction, ProjectAccess, SavedSprintEdit, SprintRepository, StorageError,
};
use crate::domain::{
    AccountId, OrganizationId, ProjectId, Sprint, SprintAttributes, SprintId, SprintViolation,
};

/// What a member asks to replace on a sprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintEdit {
    pub revision: u64,
    pub name: String,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// Why a sprint was not edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditSprintError {
    NotAllowed,
    NotFound,
    SprintNotFound,
    Violation(SprintViolation),
    ChangedMeanwhile,
    Storage(StorageError),
}

impl From<StorageError> for EditSprintError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<SprintViolation> for EditSprintError {
    fn from(violation: SprintViolation) -> Self {
        Self::Violation(violation)
    }
}

/// Edits a sprint if it is still at the revision the member read.
pub struct EditSprint<'a, R, A, C, G> {
    sprints: &'a R,
    access: &'a A,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, C, G> EditSprint<'a, R, A, C, G>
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
        sprint_id: SprintId,
        edit: SprintEdit,
    ) -> Result<Sprint, EditSprintError> {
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
            Err(Refusal::NotAllowed) => return Err(EditSprintError::NotAllowed),
            Err(Refusal::NotFound) => return Err(EditSprintError::NotFound),
        }
        let current = self
            .sprints
            .find(sprint_id)
            .await?
            .filter(|sprint| {
                sprint.project_id() == project && sprint.organization_id() == organization
            })
            .ok_or(EditSprintError::SprintNotFound)?;
        if current.revision() != edit.revision {
            return Err(EditSprintError::ChangedMeanwhile);
        }
        let (sprint, event) = current.edit(
            SprintAttributes {
                name: &edit.name,
                goal: edit.goal.as_deref(),
                start_date: edit.start_date.as_deref(),
                end_date: edit.end_date.as_deref(),
            },
            self.ids.generate(),
            actor,
            self.clock.now(),
        )?;
        let Some(event) = event else {
            return Ok(sprint);
        };
        match self.sprints.edit(sprint, edit.revision, event).await? {
            SavedSprintEdit::Saved(sprint) => Ok(*sprint),
            SavedSprintEdit::ChangedMeanwhile => Err(EditSprintError::ChangedMeanwhile),
        }
    }
}
