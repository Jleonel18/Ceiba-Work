use ceiba_kernel::Clock;

use super::ports::{
    ProjectAccess, ProjectPermission, SearchAction, SearchableIssues, StorageError,
};
use crate::domain::{
    AccountId, Language, OrganizationId, ProjectId, Query, QueryError, Separator, UnknownValue,
    export_csv,
};

/// Why nothing was exported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportIssuesError {
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
    /// The text is not a query.
    Query(QueryError),
    /// The query names something the project does not have.
    UnknownValue(UnknownValue),
    Storage(StorageError),
}

impl From<StorageError> for ExportIssuesError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<QueryError> for ExportIssuesError {
    fn from(error: QueryError) -> Self {
        Self::Query(error)
    }
}

impl From<UnknownValue> for ExportIssuesError {
    fn from(error: UnknownValue) -> Self {
        Self::UnknownValue(error)
    }
}

/// The exported file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedIssues {
    /// For its name, `<KEY>.csv`.
    pub project_key: String,
    pub csv: String,
}

/// Query use case: whoever may export takes the issues of a query as CSV
/// (E8-5).
pub struct ExportIssues<'a, I, A, C> {
    issues: &'a I,
    access: &'a A,
    clock: &'a C,
}

impl<'a, I, A, C> ExportIssues<'a, I, A, C>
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
        language: Language,
        separator: Separator,
    ) -> Result<ExportedIssues, ExportIssuesError> {
        // Asked first: whoever may not export learns nothing about the text.
        match self
            .access
            .permission(actor, organization, project, SearchAction::Export)
            .await?
        {
            ProjectPermission::Allowed => {}
            ProjectPermission::NotAllowed => return Err(ExportIssuesError::NotAllowed),
            ProjectPermission::NotFound => return Err(ExportIssuesError::NotFound),
        }
        let query = Query::parse(text)?;
        let searchable = self.issues.read(project).await?;
        let today = self.clock.now().as_utc_date_time().date();
        let found = query.run(&searchable, today, actor)?;
        let csv = export_csv(&searchable, &found, language, separator);
        Ok(ExportedIssues {
            project_key: searchable.project_key,
            csv,
        })
    }
}
