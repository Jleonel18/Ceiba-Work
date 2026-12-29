use ceiba_kernel::{Clock, IdGenerator};

use super::create::KeyedIssue;
use super::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess, ProjectPermission,
    SavedTransition, StatusInWorkflow, StorageError, WorkflowStatus,
};
use super::writers::may_write_now;
use crate::domain::{
    AccountId, Creation, IssueId, NotInPlan, OrganizationId, Placement, ProjectId, SprintId,
};

/// What a member of the project asks when they drag an issue in the backlog
/// view (E6-4, D57): to place it next to another issue of its sprint, or of
/// the backlog (of another one in the continuous board, D100). Its status does
/// not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankIssueCommand {
    pub issue: IssueId,
    /// [`Placement::After`] or [`Placement::Before`]; [`Placement::Keep`]
    /// places nothing and changes nothing.
    pub placement: Placement,
    /// The sprint in which the member sees the neighbour, `Some(None)` for
    /// none, when it may not be the one of the issue: in the continuous
    /// board the backlog is one list (E5-3, D100). `None` is the sprint of
    /// the issue (D57).
    pub neighbour_sprint: Option<Option<SprintId>>,
}

/// Why the new order was not stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RankIssueError {
    /// The actor may not write in the project.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue with that identifier in the project.
    IssueNotFound,
    /// The issue is an epic or a subtask, which the backlog view does not
    /// order (D57).
    NotInPlan,
    /// The neighbour is not an issue of the same sprint (or of the backlog,
    /// like the issue, or of the sprint the member named) that is seen, or
    /// the issue changed status meanwhile: read them again (D54, D57).
    ChangedMeanwhile,
    /// There is no available rank between the requested neighbours (D54).
    RankExhausted,
    Storage(StorageError),
}

impl From<StorageError> for RankIssueError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member of the project who may write in it orders an issue in
/// the backlog view (E6-4, D57). The rank is the one of the whole project
/// (D54): the board sees the same order. It does not raise the revision nor
/// change `updated_at`, and emits `IssueRanked`.
pub struct RankIssue<'a, R, A, S, E, C, G> {
    issues: &'a R,
    access: &'a A,
    statuses: &'a S,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, S, E, C, G> RankIssue<'a, R, A, S, E, C, G>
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
        command: RankIssueCommand,
    ) -> Result<KeyedIssue, RankIssueError> {
        // Authorization first, as when moving (D47, D54).
        let project_key = match self
            .access
            .permission(actor, organization, project, IssueAction::Write)
            .await?
        {
            ProjectPermission::Allowed { key } => key,
            ProjectPermission::NotAllowed => return Err(RankIssueError::NotAllowed),
            ProjectPermission::NotFound => return Err(RankIssueError::NotFound),
        };
        let issue = self
            .issues
            .find(command.issue)
            .await?
            .filter(|issue| {
                issue.project_id() == project && issue.organization_id() == organization
            })
            .ok_or(RankIssueError::IssueNotFound)?;
        // The status it is in, which it keeps; one that is retiring is no
        // obstacle, since nothing enters it (D54).
        let status = match self.statuses.find(project, issue.status_id()).await? {
            StatusInWorkflow::Offered(status) | StatusInWorkflow::Retiring(status) => status,
            StatusInWorkflow::Missing => return Err(RankIssueError::ChangedMeanwhile),
        };
        let Some(reordering) = issue
            .reorder_in_plan(
                &status,
                command.placement,
                Creation {
                    event_id: self.ids.generate(),
                    actor,
                    now: self.clock.now(),
                },
                self.ids.generate(),
            )
            .map_err(|NotInPlan| RankIssueError::NotInPlan)?
        else {
            let key = issue.key(&project_key);
            return Ok(KeyedIssue { issue, key });
        };
        let reordering = match command.neighbour_sprint {
            Some(sprint) => reordering.with_neighbour_in_sprint(sprint),
            None => reordering,
        };
        // The copy of the writers, refreshed once if it refuses, as every
        // write of the module does (D46).
        let mut rechecked = false;
        let saved = loop {
            match self.issues.transition(reordering.clone(), &[actor]).await? {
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
            // Without a change of status no retirement is looked at; if one
            // ever answered, the issue is no longer where it was read.
            SavedTransition::Stale | SavedTransition::StatusRetired => {
                return Err(RankIssueError::ChangedMeanwhile);
            }
            SavedTransition::NotAWriter(_) => return Err(RankIssueError::NotAllowed),
            SavedTransition::RankExhausted => return Err(RankIssueError::RankExhausted),
        };
        for event in events {
            let _ = self.events.publish(event).await;
        }
        let key = issue.key(&project_key);
        Ok(KeyedIssue { issue, key })
    }
}
