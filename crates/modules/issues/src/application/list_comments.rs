use super::ports::{IssueAction, IssueRepository, ProjectAccess, ProjectPermission, StorageError};
use crate::domain::{AccountId, Comment, IssueId, OrganizationId, ProjectId};

/// Why the comments were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListIssueCommentsError {
    /// The actor may not see the project: they may no longer work in the
    /// organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project: it does
    /// not exist, belongs to another project or was deleted (D48).
    IssueNotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListIssueCommentsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Query use case: whoever may see the project sees the comments of one of
/// its issues, from the oldest to the newest (E4-4, D49). A deleted issue
/// has no comments to read: it is not found (D48).
pub struct ListIssueComments<'a, R, A> {
    issues: &'a R,
    access: &'a A,
}

impl<'a, R, A> ListIssueComments<'a, R, A>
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
    ) -> Result<Vec<Comment>, ListIssueCommentsError> {
        match self
            .access
            .permission(actor, organization, project, IssueAction::View)
            .await?
        {
            ProjectPermission::Allowed { .. } => {}
            ProjectPermission::NotAllowed => return Err(ListIssueCommentsError::NotAllowed),
            ProjectPermission::NotFound => return Err(ListIssueCommentsError::NotFound),
        }
        self.issues
            .find(issue)
            .await?
            .filter(|issue| {
                issue.project_id() == project && issue.organization_id() == organization
            })
            .ok_or(ListIssueCommentsError::IssueNotFound)?;
        self.issues
            .list_comments(issue)
            .await?
            .ok_or(ListIssueCommentsError::IssueNotFound)
    }
}
