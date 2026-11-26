use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess, ProjectPermission, SavedWatch,
    StorageError,
};
use crate::domain::{AccountId, IssueEvent, IssueId, OrganizationId, ProjectId, Watcher};

/// Why an issue could not be watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchIssueError {
    /// The actor may no longer work in the organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project (D48).
    IssueNotFound,
    Storage(StorageError),
}

impl From<StorageError> for WatchIssueError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: whoever may see a project may watch one of its issues (E4-7,
/// D50). Watching is a preference and does not change the issue.
pub struct WatchIssue<'a, R, A, E, C, G> {
    issues: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> WatchIssue<'a, R, A, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(issues: &'a R, access: &'a A, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            issues,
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
        issue: IssueId,
    ) -> Result<(), WatchIssueError> {
        match self
            .access
            .permission(actor, organization, project, IssueAction::View)
            .await?
        {
            ProjectPermission::Allowed { .. } => {}
            ProjectPermission::NotAllowed => return Err(WatchIssueError::NotAllowed),
            ProjectPermission::NotFound => return Err(WatchIssueError::NotFound),
        }
        self.issues
            .find(issue)
            .await?
            .filter(|found| {
                found.project_id() == project && found.organization_id() == organization
            })
            .ok_or(WatchIssueError::IssueNotFound)?;

        let now = self.clock.now();
        let watcher = Watcher::new(issue, actor, now);
        let event = IssueEvent::IssueWatched {
            event_id: self.ids.generate(),
            organization_id: organization,
            project_id: project,
            issue_id: issue,
            account_id: actor,
            occurred_at: now,
        };
        match self.issues.watch(watcher, event).await? {
            SavedWatch::Watched(event) => {
                let _ = self.events.publish(*event).await;
                Ok(())
            }
            SavedWatch::AlreadyWatching => Ok(()),
            SavedWatch::IssueGone => Err(WatchIssueError::IssueNotFound),
        }
    }
}
