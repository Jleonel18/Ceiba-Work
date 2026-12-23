//! What the model may read of a project: what the person who asks sees,
//! with names instead of identifiers.

use ceiba_kernel::Id;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub key: String,
    pub name: String,
    /// The names of its statuses, in the order of the board.
    pub statuses: Vec<String>,
    /// The usernames of its members.
    pub members: Vec<String>,
    /// The planned ones and the active one.
    pub sprints: Vec<Sprint>,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprint {
    pub name: String,
    pub state: &'static str,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// Only to ask for its comments.
    pub id: Id,
    pub number: u32,
    pub issue_type: &'static str,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    /// Whether its status is one of the finished ones.
    pub done: bool,
    /// The number of its parent.
    pub parent: Option<u32>,
    pub assignee: Option<String>,
    pub priority: Option<String>,
    pub points: Option<u32>,
    pub labels: Vec<String>,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    /// The name of its sprint if it is planned or active; that it is closed
    /// otherwise.
    pub sprint: Option<String>,
    /// The numbers of the issues that must be done before it (E4-9).
    pub blocked_by: Vec<u32>,
    /// RFC 3339, in UTC.
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub author: String,
    pub text: String,
    /// RFC 3339, in UTC.
    pub written_at: String,
}
