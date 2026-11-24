use ceiba_kernel::{Id, Timestamp};

use super::comment::CommentId;
use super::fields::IssueField;
use super::issue::{IssueId, IssueKey, IssueNumber, IssueType};
use super::references::{AccountId, OrganizationId, ProjectId, StatusId};
use super::title::IssueTitle;

/// Domain events of the issues module. Every state change emits one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueEvent {
    /// An issue was created (E4-1). It carries what other modules need to
    /// know of the issue without reading it (D40); not its description,
    /// which whoever needs it reads through a use case.
    IssueCreated {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        number: IssueNumber,
        /// The key when it was created; the project may change its key
        /// later.
        key: IssueKey,
        issue_type: IssueType,
        title: IssueTitle,
        /// The status it starts in, with the name it had then.
        status_id: StatusId,
        status_name: String,
        parent_id: Option<IssueId>,
        /// Who created it: its reporter.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// One field of an issue changed (E4-2), with its value before and
    /// after as one text: the title, the description, the assignee, the
    /// priority, the points, the epic, the labels or a date. An edit that
    /// changes several fields emits one of these per field. A change of
    /// the description carries no values, only that it changed (D45).
    IssueFieldChanged {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        /// The revision of the issue after the change.
        revision: u64,
        field: IssueField,
        old_value: Option<String>,
        new_value: Option<String>,
        /// Who edited it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An issue moved from one status of the workflow to another (E4-3,
    /// D47), with both statuses and the names they had then.
    IssueTransitioned {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        /// The revision of the issue after the move.
        revision: u64,
        from_status_id: StatusId,
        from_status_name: String,
        to_status_id: StatusId,
        to_status_name: String,
        /// Who moved it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// A comment was written on an issue (E4-4, D49), with its identifier.
    /// It does not carry the body: the history is append-only, and whoever
    /// wants it reads the comments.
    CommentAdded {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        comment_id: CommentId,
        /// Who wrote it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An issue was deleted (E4-8, D48): it is no longer seen, and its
    /// number is never given again. It carries the number and the title the
    /// issue had, so the history can name it.
    IssueDeleted {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        number: IssueNumber,
        title: IssueTitle,
        /// Who deleted it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl IssueEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::IssueCreated { event_id, .. }
            | Self::IssueFieldChanged { event_id, .. }
            | Self::IssueTransitioned { event_id, .. }
            | Self::CommentAdded { event_id, .. }
            | Self::IssueDeleted { event_id, .. } => *event_id,
        }
    }

    /// The name of the event, as it is stored and shown.
    pub fn name(&self) -> &'static str {
        match self {
            Self::IssueCreated { .. } => "IssueCreated",
            Self::IssueFieldChanged { .. } => "IssueFieldChanged",
            Self::IssueTransitioned { .. } => "IssueTransitioned",
            Self::CommentAdded { .. } => "CommentAdded",
            Self::IssueDeleted { .. } => "IssueDeleted",
        }
    }

    pub fn project_id(&self) -> ProjectId {
        match self {
            Self::IssueCreated { project_id, .. }
            | Self::IssueFieldChanged { project_id, .. }
            | Self::IssueTransitioned { project_id, .. }
            | Self::CommentAdded { project_id, .. }
            | Self::IssueDeleted { project_id, .. } => *project_id,
        }
    }

    pub fn issue_id(&self) -> IssueId {
        match self {
            Self::IssueCreated { issue_id, .. }
            | Self::IssueFieldChanged { issue_id, .. }
            | Self::IssueTransitioned { issue_id, .. }
            | Self::CommentAdded { issue_id, .. }
            | Self::IssueDeleted { issue_id, .. } => *issue_id,
        }
    }

    /// Who did it.
    pub fn actor(&self) -> AccountId {
        match self {
            Self::IssueCreated { account_id, .. }
            | Self::IssueFieldChanged { account_id, .. }
            | Self::IssueTransitioned { account_id, .. }
            | Self::CommentAdded { account_id, .. }
            | Self::IssueDeleted { account_id, .. } => *account_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::IssueCreated { occurred_at, .. }
            | Self::IssueFieldChanged { occurred_at, .. }
            | Self::IssueTransitioned { occurred_at, .. }
            | Self::CommentAdded { occurred_at, .. }
            | Self::IssueDeleted { occurred_at, .. } => *occurred_at,
        }
    }
}
