use ceiba_kernel::{Id, Timestamp};

use super::{AccountId, OrganizationId, ProjectId, SprintDate, VersionId, VersionName};

/// Domain events emitted by the changes of a version (E7-1, D84). They
/// deliberately leave out the description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionEvent {
    VersionCreated {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        version_id: VersionId,
        name: VersionName,
        release_date: Option<SprintDate>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    VersionEdited {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        version_id: VersionId,
        revision: u64,
        name: VersionName,
        release_date: Option<SprintDate>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// A version was released. Its open issues go to `move_to`, another
    /// unreleased version of the project, or stay without a version: the
    /// issues module moves them in reaction to this event.
    VersionReleased {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        version_id: VersionId,
        revision: u64,
        name: VersionName,
        move_to: Option<VersionId>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl VersionEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::VersionCreated { event_id, .. }
            | Self::VersionEdited { event_id, .. }
            | Self::VersionReleased { event_id, .. } => *event_id,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::VersionCreated { .. } => "VersionCreated",
            Self::VersionEdited { .. } => "VersionEdited",
            Self::VersionReleased { .. } => "VersionReleased",
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::VersionCreated { occurred_at, .. }
            | Self::VersionEdited { occurred_at, .. }
            | Self::VersionReleased { occurred_at, .. } => *occurred_at,
        }
    }
}
