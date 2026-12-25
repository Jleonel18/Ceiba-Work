//! The order the rows of a file are created in: parents before children.

use super::context::ExistingIssue;
use super::import::{ImportedIssue, ImportedRow};
use super::problem::RowProblem;
use crate::domain::{IssueId, IssueType};

/// What a row hangs from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentRef {
    /// The row at that position of the plan, always an earlier one in rows
    /// without problem.
    Row(usize),
    /// An issue the project already has.
    Existing(IssueId, IssueType),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedIssue {
    pub issue: ImportedIssue,
    pub parent: Option<ParentRef>,
    pub problem: Option<RowProblem>,
}

pub fn plan_import(_rows: Vec<ImportedRow>, _existing: &[ExistingIssue]) -> Vec<PlannedIssue> {
    Vec::new()
}
