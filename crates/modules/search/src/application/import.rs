use super::ports::{ImportTarget, ProjectAccess, StorageError};
use crate::domain::{AccountId, FileError, OrganizationId, ProjectId, RowProblem};

/// Why a file was not looked at or imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    NotAllowed,
    /// No such project, or the actor is not a member of it.
    NotFound,
    File(FileError),
    /// What was already created stays.
    Storage(StorageError),
}

/// A row that was not created, or was created without all it asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowFailure {
    pub row: u32,
    pub problem: RowProblem,
    /// The issue is there, though a step after creating it was refused.
    pub created: bool,
}

/// What importing a file would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreview {
    pub rows: usize,
    pub ready: usize,
    pub missing_statuses: Vec<String>,
    pub can_create_statuses: bool,
    pub unknown_people: Vec<String>,
    pub ignored_columns: Vec<String>,
    pub problems: Vec<RowFailure>,
}

/// What an import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub created: usize,
    pub failed: Vec<RowFailure>,
}

/// Query use case: what a file would create, without storing (E8-5).
pub struct LookAtImport<'a, T, A> {
    target: &'a T,
    access: &'a A,
}

impl<'a, T: ImportTarget, A: ProjectAccess> LookAtImport<'a, T, A> {
    pub fn new(target: &'a T, access: &'a A) -> Self {
        Self { target, access }
    }

    pub async fn execute(
        &self,
        _actor: AccountId,
        _organization: OrganizationId,
        _project: ProjectId,
        _file: &[u8],
        _create_statuses: bool,
    ) -> Result<ImportPreview, ImportError> {
        let _ = (self.target, self.access);
        Err(ImportError::NotFound)
    }
}

/// Use case: imports the issues of a CSV file (E8-5).
pub struct ImportIssues<'a, T, A> {
    target: &'a T,
    access: &'a A,
}

impl<'a, T: ImportTarget, A: ProjectAccess> ImportIssues<'a, T, A> {
    pub fn new(target: &'a T, access: &'a A) -> Self {
        Self { target, access }
    }

    pub async fn execute(
        &self,
        _actor: AccountId,
        _organization: OrganizationId,
        _project: ProjectId,
        _file: &[u8],
        _create_statuses: bool,
    ) -> Result<ImportReport, ImportError> {
        let _ = (self.target, self.access);
        Err(ImportError::NotFound)
    }
}
