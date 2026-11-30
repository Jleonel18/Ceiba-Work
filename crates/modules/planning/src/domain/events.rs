use ceiba_kernel::{Id, Timestamp};

use super::{AccountId, OrganizationId, ProjectId, SprintDate, SprintId, SprintName};

/// Domain events emitted by sprint state changes. Goals are deliberately
/// omitted from history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SprintEvent {
    SprintCreated {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        sprint_id: SprintId,
        name: SprintName,
        start_date: Option<SprintDate>,
        end_date: Option<SprintDate>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    SprintEdited {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        sprint_id: SprintId,
        revision: u64,
        name: SprintName,
        start_date: Option<SprintDate>,
        end_date: Option<SprintDate>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    SprintStarted {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        sprint_id: SprintId,
        revision: u64,
        name: SprintName,
        start_date: SprintDate,
        end_date: SprintDate,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An active sprint was closed (E6-3, D56). Its unfinished issues go to
    /// `move_to`, a planned sprint of the project, or to the backlog: the
    /// issues module moves them in reaction to this event.
    SprintClosed {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        sprint_id: SprintId,
        revision: u64,
        name: SprintName,
        move_to: Option<SprintId>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl SprintEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::SprintCreated { event_id, .. }
            | Self::SprintEdited { event_id, .. }
            | Self::SprintStarted { event_id, .. }
            | Self::SprintClosed { event_id, .. } => *event_id,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::SprintCreated { .. } => "SprintCreated",
            Self::SprintEdited { .. } => "SprintEdited",
            Self::SprintStarted { .. } => "SprintStarted",
            Self::SprintClosed { .. } => "SprintClosed",
        }
    }
}
