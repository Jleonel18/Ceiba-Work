use ceiba_kernel::Clock;

use super::ports::{ProjectAccess, SearchableIssues, StorageError};
use crate::domain::{
    AccountId, Language, OrganizationId, ProjectId, QueryError, UnknownValue,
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

/// The exported file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedIssues {
    /// For its name, `<KEY>.csv`.
    pub project_key: String,
    pub csv: String,
}

/// Query use case: exports the issues of a query as CSV (E8-5).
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
        _actor: AccountId,
        _organization: OrganizationId,
        _project: ProjectId,
        _text: &str,
        _language: Language,
    ) -> Result<ExportedIssues, ExportIssuesError> {
        let _ = (self.issues, self.access, self.clock);
        Err(ExportIssuesError::NotFound)
    }
}
