//! What the plugin shows of the projects of a person, and who asks. The
//! identifiers are only to ask again: an assistant names things by their
//! keys and names, as people do. Only a sprint may need its identifier,
//! because its name can be repeated.

use ceiba_kernel::Id;

/// Whoever a personal token acts as, in one organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caller {
    pub account: Id,
    pub organization: Id,
    /// Whether the token also lets change things, not only see them.
    pub may_change: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSummary {
    pub id: Id,
    pub key: String,
    pub name: String,
    /// The role of the person in it.
    pub role: &'static str,
}

/// A project with what its issues may refer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub id: Id,
    pub key: String,
    pub name: String,
    pub role: &'static str,
    /// In the order of the board.
    pub statuses: Vec<Status>,
    pub members: Vec<Member>,
    /// The planned ones and the active one.
    pub sprints: Vec<Sprint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub id: Id,
    pub name: String,
    /// `to_do`, `in_progress` or `done`.
    pub category: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: Id,
    pub username: String,
    pub role: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprint {
    pub id: Id,
    pub name: String,
    pub state: &'static str,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// An issue as it is now. An edit is a copy with other values: `revision`
/// says which one it was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub id: Id,
    pub number: u32,
    pub issue_type: &'static str,
    pub title: String,
    pub description: Option<String>,
    pub status: Id,
    pub parent: Option<Id>,
    pub assignee: Option<Id>,
    pub reporter: Id,
    pub priority: Option<String>,
    pub points: Option<u32>,
    pub labels: Vec<String>,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub sprint: Option<Id>,
    /// The issues that must be done before it (E4-9).
    pub blocked_by: Vec<Id>,
    pub revision: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewIssue {
    pub issue_type: String,
    pub title: String,
    pub description: Option<String>,
    pub parent: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// The username of who wrote it.
    pub author: String,
    pub text: String,
    pub written_at: String,
}
