use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess, ProjectPermission, SavedDeletion,
    StorageError,
};
use super::writers::may_write_now;
use crate::domain::{AccountId, Creation, IssueId, OrganizationId, ProjectId};

/// Why the issue was not deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteIssueError {
    /// The actor may not delete issues in the project.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project: it does
    /// not exist, belongs to another project or was deleted before.
    IssueNotFound,
    /// An issue that is seen has it as parent: delete those or give them
    /// another parent first (D48).
    HasChildren,
    Storage(StorageError),
}

impl From<StorageError> for DeleteIssueError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a member of the project who may delete its issues deletes one
/// (E4-8, D48). The deletion is logical and emits `IssueDeleted`; an issue
/// with children that are seen is not deleted, and the revision is not
/// compared.
pub struct DeleteIssue<'a, R, A, E, C, G> {
    issues: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> DeleteIssue<'a, R, A, E, C, G>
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
    ) -> Result<(), DeleteIssueError> {
        // Authorization first, as for every other change of an issue.
        match self
            .access
            .permission(actor, organization, project, IssueAction::Delete)
            .await?
        {
            ProjectPermission::Allowed { .. } => {}
            ProjectPermission::NotAllowed => return Err(DeleteIssueError::NotAllowed),
            ProjectPermission::NotFound => return Err(DeleteIssueError::NotFound),
        }
        let issue = self
            .issues
            .find(issue)
            .await?
            .filter(|issue| {
                issue.project_id() == project && issue.organization_id() == organization
            })
            .ok_or(DeleteIssueError::IssueNotFound)?;
        let deletion = issue.delete(Creation {
            event_id: self.ids.generate(),
            actor,
            now: self.clock.now(),
        });
        // Checked again against the copy of the writers, in the transaction
        // of the save, and a refusal of a copy out of date is corrected by
        // asking projects again, once (D46, D48).
        let mut rechecked = false;
        let saved = loop {
            match self.issues.delete(deletion.clone(), &[actor]).await? {
                SavedDeletion::NotAWriter(account)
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
        let event = match saved {
            SavedDeletion::Deleted(event) => *event,
            SavedDeletion::Gone => return Err(DeleteIssueError::IssueNotFound),
            SavedDeletion::HasChildren => return Err(DeleteIssueError::HasChildren),
            SavedDeletion::NotAWriter(_) => return Err(DeleteIssueError::NotAllowed),
        };
        // Already stored with the deletion; telling the others is best
        // effort, as in the other modules.
        let _ = self.events.publish(event).await;
        Ok(())
    }
}
