use ceiba_kernel::{Clock, IdGenerator};

use super::create::KeyedIssue;
use super::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess, ProjectPermission,
    SavedTransition, StatusInWorkflow, StorageError, WorkflowStatus,
};
use super::writers::may_write_now;
use crate::domain::{AccountId, Creation, IssueId, OrganizationId, Placement, ProjectId, StatusId};

/// What a member of the project asks to move (E4-3): an issue, from the
/// status the interface showed to another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionIssueCommand {
    pub issue: IssueId,
    /// The status the issue leaves: if it is no longer in it, nothing is
    /// stored (D47).
    pub from: StatusId,
    pub to: StatusId,
    pub placement: Placement,
    /// The status in which whoever moves sees the neighbour; the one the
    /// issue goes to if missing (D98).
    pub neighbour_status: Option<StatusId>,
}

/// Why the move was not stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionIssueError {
    /// The actor may not write in the project.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue with that identifier in the project.
    IssueNotFound,
    /// The status it goes to is not a status of the workflow of the
    /// project.
    StatusNotFound,
    /// The status it goes to is being removed from the workflow (D42).
    StatusRetiring,
    /// Someone else moved the issue meanwhile: read it again (D47).
    ChangedMeanwhile,
    /// There is no available rank between the requested neighbours (D54).
    RankExhausted,
    Storage(StorageError),
}

impl From<StorageError> for TransitionIssueError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member of the project who may write in it moves an issue to
/// another status of the workflow (E4-3, D47). The transitions are free; the
/// move is stored only if the issue is still in the status it leaves, and
/// emits `IssueTransitioned`.
pub struct TransitionIssue<'a, R, A, S, E, C, G> {
    issues: &'a R,
    access: &'a A,
    statuses: &'a S,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, S, E, C, G> TransitionIssue<'a, R, A, S, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    S: WorkflowStatus,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        issues: &'a R,
        access: &'a A,
        statuses: &'a S,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            issues,
            access,
            statuses,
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
        command: TransitionIssueCommand,
    ) -> Result<KeyedIssue, TransitionIssueError> {
        // Authorization first, as when creating and editing (D40, D45).
        let project_key = match self
            .access
            .permission(actor, organization, project, IssueAction::Write)
            .await?
        {
            ProjectPermission::Allowed { key } => key,
            ProjectPermission::NotAllowed => return Err(TransitionIssueError::NotAllowed),
            ProjectPermission::NotFound => return Err(TransitionIssueError::NotFound),
        };
        let issue = self
            .issues
            .find(command.issue)
            .await?
            .filter(|issue| {
                issue.project_id() == project && issue.organization_id() == organization
            })
            .ok_or(TransitionIssueError::IssueNotFound)?;
        if issue.status_id() != command.from {
            return Err(TransitionIssueError::ChangedMeanwhile);
        }
        if command.to == command.from && command.placement == Placement::Keep {
            // Already there: no event and no new revision (D47).
            let key = issue.key(&project_key);
            return Ok(KeyedIssue { issue, key });
        }
        // The status it leaves, for its name in the event. Leaving a status
        // that is retiring is how it is emptied (D47).
        let from = match self.statuses.find(project, command.from).await? {
            StatusInWorkflow::Offered(status) | StatusInWorkflow::Retiring(status) => status,
            // The issue is in a status the workflow no longer has: it
            // changed since the issue was read.
            StatusInWorkflow::Missing => return Err(TransitionIssueError::ChangedMeanwhile),
        };
        let to = if command.to == command.from {
            from.clone()
        } else {
            match self.statuses.find(project, command.to).await? {
                StatusInWorkflow::Offered(status) => status,
                StatusInWorkflow::Retiring(_) => {
                    return Err(TransitionIssueError::StatusRetiring);
                }
                StatusInWorkflow::Missing => return Err(TransitionIssueError::StatusNotFound),
            }
        };
        // `IssueRanked` and `IssueTransitioned` are stored in separate rows,
        // each with its own identifier (D54).
        let Some(transition) = issue.transition(
            &from,
            &to,
            command.placement,
            Creation {
                event_id: self.ids.generate(),
                actor,
                now: self.clock.now(),
            },
            self.ids.generate(),
        ) else {
            let key = issue.key(&project_key);
            return Ok(KeyedIssue { issue, key });
        };
        let transition =
            transition.with_neighbour_in(command.neighbour_status.unwrap_or(command.to));
        // Checked again against the copy of the writers, in the transaction
        // of the save, and a refusal of a copy out of date is corrected by
        // asking projects again, once (D46).
        let mut rechecked = false;
        let saved = loop {
            match self.issues.transition(transition.clone(), &[actor]).await? {
                SavedTransition::NotAWriter(account)
                    if !rechecked
                        && may_write_now(
                            self.issues,
                            self.access,
                            account,
                            organization,
                            project,
                        )
                        .await? =>
                {
                    rechecked = true;
                }
                saved => break saved,
            }
        };
        let (issue, events) = match saved {
            SavedTransition::Moved(moved) => *moved,
            SavedTransition::Stale => return Err(TransitionIssueError::ChangedMeanwhile),
            SavedTransition::StatusRetired => return Err(TransitionIssueError::StatusRetiring),
            SavedTransition::NotAWriter(_) => return Err(TransitionIssueError::NotAllowed),
            SavedTransition::RankExhausted => return Err(TransitionIssueError::RankExhausted),
        };
        // Already stored with the issue; telling the others is best effort,
        // as in the other modules.
        for event in events {
            let _ = self.events.publish(event).await;
        }
        let key = issue.key(&project_key);
        Ok(KeyedIssue { issue, key })
    }
}
