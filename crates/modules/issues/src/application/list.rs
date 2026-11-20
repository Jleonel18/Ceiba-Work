use super::create::KeyedIssue;
use super::ports::{IssueAction, IssueRepository, ProjectAccess, ProjectPermission, StorageError};
use crate::domain::{AccountId, OrganizationId, ProjectId};

/// Why the issues were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListIssuesError {
    /// The actor may not see the project: they may no longer work in the
    /// organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListIssuesError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Query use case: whoever may see the project sees its issues, by number,
/// with their keys made with the current key of the project (D43).
pub struct ListIssues<'a, R, A> {
    issues: &'a R,
    access: &'a A,
}

impl<'a, R, A> ListIssues<'a, R, A>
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
    ) -> Result<Vec<KeyedIssue>, ListIssuesError> {
        let key = match self
            .access
            .permission(actor, organization, project, IssueAction::View)
            .await?
        {
            ProjectPermission::Allowed { key } => key,
            ProjectPermission::NotAllowed => return Err(ListIssuesError::NotAllowed),
            ProjectPermission::NotFound => return Err(ListIssuesError::NotFound),
        };
        Ok(self
            .issues
            .list(project)
            .await?
            .into_iter()
            .map(|issue| {
                let key = issue.key(&key);
                KeyedIssue { issue, key }
            })
            .collect())
    }
}
