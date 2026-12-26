use ceiba_kernel::{Id, Timestamp};

use super::{AccountId, FilterId, OrganizationId, ProjectId};

/// Domain events of the saved filters (E8-2). They leave out the name and
/// the query: a private filter is private.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterEvent {
    FilterSaved {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        filter_id: FilterId,
        revision: u64,
        shared: bool,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    FilterEdited {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        filter_id: FilterId,
        revision: u64,
        shared: bool,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    FilterDeleted {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        filter_id: FilterId,
        shared: bool,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl FilterEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::FilterSaved { event_id, .. }
            | Self::FilterEdited { event_id, .. }
            | Self::FilterDeleted { event_id, .. } => *event_id,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::FilterSaved { .. } => "FilterSaved",
            Self::FilterEdited { .. } => "FilterEdited",
            Self::FilterDeleted { .. } => "FilterDeleted",
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::FilterSaved { occurred_at, .. }
            | Self::FilterEdited { occurred_at, .. }
            | Self::FilterDeleted { occurred_at, .. } => *occurred_at,
        }
    }
}
