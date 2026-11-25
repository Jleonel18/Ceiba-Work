use super::ports::{IssueAction, IssueRepository, ProjectAccess, ProjectPermission, StorageError};
use crate::domain::{AccountId, IssueEvent, IssueId, OrganizationId, ProjectId};

/// Why the history of an issue was not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListIssueHistoryError {
    /// The actor may no longer work in the organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project (D48).
    IssueNotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListIssueHistoryError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Query use case: whoever may see a project sees the history of one of its
/// issues (E4-7, D50).
pub struct ListIssueHistory<'a, R, A> {
    issues: &'a R,
    access: &'a A,
}

impl<'a, R, A> ListIssueHistory<'a, R, A>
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
    ) -> Result<Vec<IssueEvent>, ListIssueHistoryError> {
        match self
            .access
            .permission(actor, organization, project, IssueAction::View)
            .await?
        {
            ProjectPermission::Allowed { .. } => {}
            ProjectPermission::NotAllowed => return Err(ListIssueHistoryError::NotAllowed),
            ProjectPermission::NotFound => return Err(ListIssueHistoryError::NotFound),
        }
        self.issues
            .find(issue)
            .await?
            .filter(|found| {
                found.project_id() == project && found.organization_id() == organization
            })
            .ok_or(ListIssueHistoryError::IssueNotFound)?;
        self.issues
            .history(issue)
            .await?
            .ok_or(ListIssueHistoryError::IssueNotFound)
    }
}
