use ceiba_kernel::{Id, Timestamp};

/// What happened in an issue, as the bell tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Assigned,
    Mentioned,
    Commented,
    Attached,
    /// The name of its new status.
    StatusChanged(String),
}

/// One thing a person has not read yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub what: What,
    /// The username of who did it.
    pub actor: String,
    pub project: Id,
    pub issue: Id,
    /// Such as `TIE-7`.
    pub issue_key: String,
    pub issue_title: String,
    pub occurred_at: Timestamp,
}
