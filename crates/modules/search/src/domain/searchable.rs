//! What a query is run over: the issues of one project, as this module sees
//! them, and the names a query may compare with.

use ceiba_kernel::Timestamp;
use time::Date;

use super::{AccountId, IssueId};

/// The type of an issue, in the order a query sorts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IssueType {
    Epic,
    Story,
    Task,
    Bug,
    Subtask,
}

/// The priority of an issue, from the lowest to the highest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Lowest,
    Low,
    Medium,
    High,
    Highest,
}

/// The group a status belongs to, in the order of the workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StatusGroup {
    ToDo,
    InProgress,
    Done,
}

/// A status of the workflow of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchedStatus {
    pub name: String,
    pub group: StatusGroup,
}

/// A sprint of the project. Names may repeat (E6-1), so an issue carries
/// its own sprint and not only the name of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchedSprint {
    pub name: String,
    pub active: bool,
}

/// Who an issue is assigned to or was created by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchedPerson {
    pub account: AccountId,
    /// `None` when the name is not known: someone who left.
    pub name: Option<String>,
}

/// An issue with every field a query looks at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchedIssue {
    pub id: IssueId,
    pub number: u32,
    /// Such as `PC-12`.
    pub key: String,
    pub issue_type: IssueType,
    /// The name of its status.
    pub status: String,
    pub assignee: Option<SearchedPerson>,
    pub reporter: SearchedPerson,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    pub labels: Vec<String>,
    pub sprint: Option<SearchedSprint>,
    /// The name of its version.
    pub version: Option<String>,
    /// The key of its parent issue or epic.
    pub parent: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub start: Option<Date>,
    pub due: Option<Date>,
    pub created: Timestamp,
    pub updated: Timestamp,
    /// Its place in the backlog, compared byte by byte (D54).
    pub rank: String,
}

/// The issues of a project and what it has that a query may name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Searchable {
    /// The key of the project, such as `PC`: it names the exported file.
    pub project_key: String,
    pub issues: Vec<SearchedIssue>,
    /// In the order of the workflow.
    pub statuses: Vec<SearchedStatus>,
    /// Every sprint of the project, closed ones too.
    pub sprints: Vec<SearchedSprint>,
    /// The names of its versions.
    pub versions: Vec<String>,
    /// The names of its members. Who appears in the issues counts too.
    pub people: Vec<String>,
}
