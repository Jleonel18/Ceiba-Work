use ceiba_kernel::Id;

use super::ports::{ProjectAccess, ProjectLog, ProjectPermission, StorageError};
use crate::domain::{AccountId, Activity, OrganizationId, ProjectId};

/// Entries of a page of the activity when none is asked for, as in the
/// history of an issue (D50).
pub const ACTIVITY_PAGE_DEFAULT: usize = 50;
/// The most entries a page of the activity holds.
pub const ACTIVITY_PAGE_MAX: usize = 100;

/// The size of a page: the asked one between 1 and the maximum, or the
/// default.
fn page_size(limit: Option<usize>) -> usize {
    limit.map_or(ACTIVITY_PAGE_DEFAULT, |limit| {
        limit.clamp(1, ACTIVITY_PAGE_MAX)
    })
}

/// One page of the activity of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityPage {
    pub entries: Vec<Activity>,
    /// The cursor of the next page: the last entry of this one, if more
    /// follow.
    pub next: Option<Id>,
}

/// Why the activity of a project was not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListProjectActivityError {
    /// The actor may no longer work in the organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
    Storage(StorageError),
}

impl From<StorageError> for ListProjectActivityError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Query use case: whoever may see a project sees what happened in it
/// (E10-2, D96).
pub struct ListProjectActivity<'a, L, A> {
    log: &'a L,
    access: &'a A,
}

impl<'a, L, A> ListProjectActivity<'a, L, A>
where
    L: ProjectLog,
    A: ProjectAccess,
{
    pub fn new(log: &'a L, access: &'a A) -> Self {
        Self { log, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        after: Option<Id>,
        limit: Option<usize>,
    ) -> Result<ActivityPage, ListProjectActivityError> {
        match self.access.may_view(actor, organization, project).await? {
            ProjectPermission::Allowed => {}
            ProjectPermission::NotAllowed => return Err(ListProjectActivityError::NotAllowed),
            ProjectPermission::NotFound => return Err(ListProjectActivityError::NotFound),
        }
        let size = page_size(limit);
        // One more than the page: whether another page follows.
        let mut entries = self.log.activity(project, after, size + 1).await?;
        let next = if entries.len() > size {
            entries.truncate(size);
            entries.last().map(|entry| entry.id)
        } else {
            None
        };
        Ok(ActivityPage { entries, next })
    }
}

#[cfg(test)]
mod tests {
    use super::{ACTIVITY_PAGE_DEFAULT, ACTIVITY_PAGE_MAX, page_size};

    #[test]
    fn a_page_holds_the_default_or_the_asked_size_within_bounds() {
        assert_eq!(page_size(None), ACTIVITY_PAGE_DEFAULT);
        assert_eq!(page_size(Some(0)), 1);
        assert_eq!(page_size(Some(7)), 7);
        assert_eq!(page_size(Some(ACTIVITY_PAGE_MAX + 1)), ACTIVITY_PAGE_MAX);
    }
}
