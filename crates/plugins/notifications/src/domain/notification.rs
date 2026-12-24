use ceiba_kernel::{Id, Timestamp};

use super::references::{AccountId, IssueId, NotificationId, OrganizationId, ProjectId};

/// Why someone is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// The issue was given to them.
    Assigned,
    /// A comment or the description of a new issue names them.
    Mentioned,
    /// A comment on an issue they follow.
    Commented,
    /// A file attached to an issue they follow (E4-6, D82).
    Attached,
    /// An issue they follow moved to the status called `to`.
    StatusChanged { to: String },
}

impl Reason {
    /// The name it is stored and sent with.
    pub fn id(&self) -> &'static str {
        match self {
            Self::Assigned => "assigned",
            Self::Mentioned => "mentioned",
            Self::Commented => "commented",
            Self::Attached => "attached",
            Self::StatusChanged { .. } => "status_changed",
        }
    }

    /// The name of the status, if that is what changed.
    pub fn status(&self) -> Option<&str> {
        match self {
            Self::StatusChanged { to } => Some(to),
            Self::Assigned | Self::Mentioned | Self::Commented | Self::Attached => None,
        }
    }

    /// The inverse of [`Self::id`] and [`Self::status`].
    pub fn from_parts(id: &str, status: Option<String>) -> Option<Self> {
        match (id, status) {
            ("assigned", None) => Some(Self::Assigned),
            ("mentioned", None) => Some(Self::Mentioned),
            ("commented", None) => Some(Self::Commented),
            ("attached", None) => Some(Self::Attached),
            ("status_changed", Some(to)) => Some(Self::StatusChanged { to }),
            _ => None,
        }
    }
}

/// One thing one person is told: at most one per person and event. The
/// names are those of the moment, as in the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: NotificationId,
    pub recipient_id: AccountId,
    /// The event of the change log it tells.
    pub event_id: Id,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub issue_id: IssueId,
    pub issue_number: u32,
    pub issue_title: String,
    pub actor_name: String,
    pub reason: Reason,
    pub occurred_at: Timestamp,
    pub read_at: Option<Timestamp>,
}
