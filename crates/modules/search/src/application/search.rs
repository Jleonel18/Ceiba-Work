use ceiba_kernel::Clock;

use super::ports::{
    ProjectAccess, ProjectPermission, SearchAction, SearchableIssues, StorageError,
};
use crate::domain::{
    AccountId, IssueId, OrganizationId, ProjectId, Query, QueryError, UnknownValue,
};

/// Why a search gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchIssuesError {
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
    /// The text is not a query.
    Query(QueryError),
    /// The query names something the project does not have.
    UnknownValue(UnknownValue),
    Storage(StorageError),
}

impl From<StorageError> for SearchIssuesError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<QueryError> for SearchIssuesError {
    fn from(error: QueryError) -> Self {
        Self::Query(error)
    }
}

impl From<UnknownValue> for SearchIssuesError {
    fn from(error: UnknownValue) -> Self {
        Self::UnknownValue(error)
    }
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundIssues {
    /// In the order of the query.
    pub issues: Vec<IssueId>,
    /// What was read from the text, to write it back.
    pub query: Query,
}

/// Query use case: whoever may see the project searches its issues (E8-1).
pub struct SearchIssues<'a, I, A, C> {
    issues: &'a I,
    access: &'a A,
    clock: &'a C,
}

impl<'a, I, A, C> SearchIssues<'a, I, A, C>
where
    I: SearchableIssues,
    A: ProjectAccess,
    C: Clock,
{
    pub fn new(issues: &'a I, access: &'a A, clock: &'a C) -> Self {
        Self {
            issues,
            access,
            clock,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        text: &str,
    ) -> Result<FoundIssues, SearchIssuesError> {
        // Asked first: whoever may not search learns nothing about the text.
        match self
            .access
            .permission(actor, organization, project, SearchAction::View)
            .await?
        {
            ProjectPermission::Allowed => {}
            ProjectPermission::NotAllowed => return Err(SearchIssuesError::NotAllowed),
            ProjectPermission::NotFound => return Err(SearchIssuesError::NotFound),
        }
        let query = Query::parse(text)?;
        let searchable = self.issues.read(project).await?;
        let today = self.clock.now().as_utc_date_time().date();
        let issues = query.run(&searchable, today, actor)?;
        Ok(FoundIssues { issues, query })
    }
}
