use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess, ProjectPermission, SavedUnwatch,
    StorageError,
};
use crate::domain::{AccountId, IssueEvent, IssueId, OrganizationId, ProjectId};

/// Why an issue could not be unwatched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnwatchIssueError {
    /// The actor may no longer work in the organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project (D48).
    IssueNotFound,
    Storage(StorageError),
}

impl From<StorageError> for UnwatchIssueError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: whoever may see a project may stop watching one of its issues
/// (E4-7, D50). This changes a preference, not the issue.
pub struct UnwatchIssue<'a, R, A, E, C, G> {
    issues: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> UnwatchIssue<'a, R, A, E, C, G>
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
    ) -> Result<(), UnwatchIssueError> {
        match self
            .access
            .permission(actor, organization, project, IssueAction::View)
            .await?
        {
            ProjectPermission::Allowed { .. } => {}
            ProjectPermission::NotAllowed => return Err(UnwatchIssueError::NotAllowed),
            ProjectPermission::NotFound => return Err(UnwatchIssueError::NotFound),
        }
        self.issues
            .find(issue)
            .await?
            .filter(|found| {
                found.project_id() == project && found.organization_id() == organization
            })
            .ok_or(UnwatchIssueError::IssueNotFound)?;

        let event = IssueEvent::IssueUnwatched {
            event_id: self.ids.generate(),
            organization_id: organization,
            project_id: project,
            issue_id: issue,
            account_id: actor,
            occurred_at: self.clock.now(),
        };
        match self.issues.unwatch(issue, actor, event).await? {
            SavedUnwatch::Unwatched(event) => {
                let _ = self.events.publish(*event).await;
                Ok(())
            }
            SavedUnwatch::NotWatching => Ok(()),
            SavedUnwatch::IssueGone => Err(UnwatchIssueError::IssueNotFound),
        }
    }
}
