use super::ports::{IssueAction, IssueRepository, ProjectAccess, ProjectPermission, StorageError};
use crate::domain::{AccountId, IssueId, OrganizationId, ProjectId, Watcher};

/// Why the watchers of an issue were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListIssueWatchersError {
    /// The actor may no longer work in the organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project (D48).
    IssueNotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListIssueWatchersError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Query use case: whoever may see a project sees the accounts watching one
/// of its issues (E4-7, D50).
pub struct ListIssueWatchers<'a, R, A> {
    issues: &'a R,
    access: &'a A,
}

impl<'a, R, A> ListIssueWatchers<'a, R, A>
where
    R: IssueRepository,
    A: ProjectAccess,
{
    pub fn new(issues: &'a R, access: &'a A) -> Self {
        Self { issues, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
    ) -> Result<Vec<Watcher>, ListIssueWatchersError> {
        match self
            .access
            .permission(actor, organization, project, IssueAction::View)
            .await?
        {
            ProjectPermission::Allowed { .. } => {}
            ProjectPermission::NotAllowed => return Err(ListIssueWatchersError::NotAllowed),
            ProjectPermission::NotFound => return Err(ListIssueWatchersError::NotFound),
        }
        self.issues
            .find(issue)
            .await?
            .filter(|found| {
                found.project_id() == project && found.organization_id() == organization
            })
            .ok_or(ListIssueWatchersError::IssueNotFound)?;
        self.issues
            .list_watchers(issue)
            .await?
            .ok_or(ListIssueWatchersError::IssueNotFound)
    }
}
