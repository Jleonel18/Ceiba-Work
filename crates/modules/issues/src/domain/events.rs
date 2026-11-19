use ceiba_kernel::{Id, Timestamp};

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
}

impl IssueEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::IssueCreated { event_id, .. } => *event_id,
        }
    }

    /// The name of the event, as it is stored and shown.
    pub fn name(&self) -> &'static str {
        match self {
            Self::IssueCreated { .. } => "IssueCreated",
        }
    }

    pub fn project_id(&self) -> ProjectId {
        match self {
            Self::IssueCreated { project_id, .. } => *project_id,
        }
    }

    pub fn issue_id(&self) -> IssueId {
        match self {
            Self::IssueCreated { issue_id, .. } => *issue_id,
        }
    }

    /// Who did it.
    pub fn actor(&self) -> AccountId {
        match self {
            Self::IssueCreated { account_id, .. } => *account_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::IssueCreated { occurred_at, .. } => *occurred_at,
        }
    }
}
