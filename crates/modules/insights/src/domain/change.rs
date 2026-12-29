//! What the reports count (E10-1, D97): the changes of a project that move
//! a number, in the words of this module.

use ceiba_kernel::Timestamp;

use super::activity::{IssueType, StatusGroup};
use super::references::{AccountId, IssueId, SprintId, StatusId};

/// A status of the workflow, as it was when it was added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub id: StatusId,
    pub name: String,
    pub group: StatusGroup,
}

/// What a sprint was called and its last day, as `2027-01-08`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintPlan {
    pub name: String,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The statuses the workflow is born with, in order.
    WorkflowCreated(Vec<Status>),
    /// Goes after the others.
    StatusAdded(Status),
    StatusRenamed {
        status: StatusId,
        name: String,
    },
    StatusRegrouped {
        status: StatusId,
        group: StatusGroup,
    },
    StatusesReordered(Vec<StatusId>),
    StatusRemoved(StatusId),
    IssueCreated {
        issue: IssueId,
        issue_type: IssueType,
        status: StatusId,
    },
    IssueMoved {
        issue: IssueId,
        to: StatusId,
    },
    IssueEstimated {
        issue: IssueId,
        points: Option<u32>,
    },
    /// To a sprint, or to the backlog.
    IssuePlanned {
        issue: IssueId,
        sprint: Option<SprintId>,
    },
    IssueAssigned {
        issue: IssueId,
        assignee: Option<AccountId>,
    },
    IssueDeleted(IssueId),
    SprintStarted {
        sprint: SprintId,
        plan: SprintPlan,
    },
    /// A sprint that has started keeps both dates, so it still has a last
    /// day.
    SprintEdited {
        sprint: SprintId,
        plan: SprintPlan,
    },
    SprintClosed(SprintId),
}

/// A change, and when it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectChange {
    pub at: Timestamp,
    pub what: Change,
}
