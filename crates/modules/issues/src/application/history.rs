use super::ports::{IssueAction, IssueRepository, ProjectAccess, ProjectPermission, StorageError};
use ceiba_kernel::Id;

use crate::domain::{AccountId, IssueEvent, IssueId, OrganizationId, ProjectId};

/// Entries of a page of history when none is asked for (D50).
pub const HISTORY_PAGE_DEFAULT: usize = 50;
/// The most entries a page of history holds (D50).
pub const HISTORY_PAGE_MAX: usize = 100;

/// The size of a page: the asked one between 1 and the maximum, or the
/// default.
fn page_size(limit: Option<usize>) -> usize {
    limit.map_or(HISTORY_PAGE_DEFAULT, |limit| {
        limit.clamp(1, HISTORY_PAGE_MAX)
    })
}

/// One page of the history of an issue (D50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPage {
    pub events: Vec<IssueEvent>,
    /// The cursor of the next page: the identifier of the last event of
    /// this one, if more follow.
    pub next: Option<Id>,
}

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
        after: Option<Id>,
        limit: Option<usize>,
    ) -> Result<HistoryPage, ListIssueHistoryError> {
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
        let size = page_size(limit);
        // One more than the page: whether another page follows.
        let mut events = self
            .issues
            .history(issue, after, size + 1)
            .await?
            .ok_or(ListIssueHistoryError::IssueNotFound)?;
        let next = if events.len() > size {
            events.truncate(size);
            events.last().map(IssueEvent::id)
        } else {
            None
        };
        Ok(HistoryPage { events, next })
    }
}

#[cfg(test)]
mod tests {
    use super::{HISTORY_PAGE_DEFAULT, HISTORY_PAGE_MAX, page_size};

    #[test]
    fn a_page_holds_the_default_or_the_asked_size_within_bounds() {
        assert_eq!(page_size(None), HISTORY_PAGE_DEFAULT);
        assert_eq!(page_size(Some(0)), 1);
        assert_eq!(page_size(Some(7)), 7);
        assert_eq!(page_size(Some(HISTORY_PAGE_MAX + 1)), HISTORY_PAGE_MAX);
    }
}
