//! What the rows of an imported file say.

use time::Date;

use super::problem::{FileError, RowProblem};
use crate::domain::{IssueType, Priority, StatusGroup};

/// An issue as a row of a file says it, not yet matched with the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedIssue {
    /// The number of its row as a spreadsheet shows it: the header is 1.
    pub row: u32,
    /// The key and the identifier it had where it comes from, which the
    /// parents of other rows may name.
    pub key: Option<String>,
    pub file_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub issue_type: IssueType,
    pub status: Option<String>,
    pub status_group: Option<StatusGroup>,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    /// Names, in the order of the file.
    pub sprints: Vec<String>,
    pub versions: Vec<String>,
    /// The ways the row names its parent, by key or identifier.
    pub parents: Vec<String>,
    pub start: Option<Date>,
    pub due: Option<Date>,
}

/// A row, with why it cannot be imported as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedRow {
    pub issue: ImportedIssue,
    pub problem: Option<RowProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFile {
    pub rows: Vec<ImportedRow>,
    /// The headers that are not imported.
    pub ignored_columns: Vec<String>,
}

/// Reads a CSV file, ours or Jira's.
pub fn read_import(_bytes: &[u8]) -> Result<ImportFile, FileError> {
    Err(FileError::Empty)
}
