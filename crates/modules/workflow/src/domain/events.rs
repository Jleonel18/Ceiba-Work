use ceiba_kernel::{Id, Timestamp};

use super::references::{AccountId, ProjectId};
use super::status::{RetirementMark, Status, StatusCategory, StatusId, StatusName};
use super::template::{BoardMode, WorkflowTemplate};
use super::workflow::ConfiguredColumn;

/// Domain events of the workflow module. Every state change emits one.
///
/// They carry the actor, the project and the instant, like every project
/// event; the ones about a status carry its name too, so the activity of
/// the project can show it without reading the workflow (D37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowEvent {
    /// The workflow of a new project was prepared from its template, in
    /// reaction to `ProjectCreated` (D24, D37). Its actor is whoever
    /// created the project.
    WorkflowCreated {
        event_id: Id,
        project_id: ProjectId,
        template: WorkflowTemplate,
        /// Every status, in order.
        statuses: Vec<Status>,
        default_done: StatusId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    StatusAdded {
        event_id: Id,
        project_id: ProjectId,
        status_id: StatusId,
        name: StatusName,
        category: StatusCategory,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    StatusRenamed {
        event_id: Id,
        project_id: ProjectId,
        status_id: StatusId,
        from: StatusName,
        to: StatusName,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    StatusCategoryChanged {
        event_id: Id,
        project_id: ProjectId,
        status_id: StatusId,
        name: StatusName,
        /// The new group.
        category: StatusCategory,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    StatusesReordered {
        event_id: Id,
        project_id: ProjectId,
        /// Every status, in the new order.
        order: Vec<StatusId>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The statuses were grouped into the columns of the board (E5-5, D98).
    BoardColumnsConfigured {
        event_id: Id,
        project_id: ProjectId,
        /// Every column, from left to right.
        columns: Vec<ConfiguredColumn>,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The board went from sprints to continuous, or back (E5-3, D100).
    BoardModeChanged {
        event_id: Id,
        project_id: ProjectId,
        /// The new mode.
        mode: BoardMode,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The status started to be removed: it is retiring, and no new issue
    /// starts in it (D42). The reaction `workflow.status-retirement` finishes
    /// the removal if whoever started it did not.
    StatusRetiring {
        event_id: Id,
        project_id: ProjectId,
        status_id: StatusId,
        name: StatusName,
        mark: RetirementMark,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The status had issues: it is back in the workflow (D42).
    StatusRetirementCancelled {
        event_id: Id,
        project_id: ProjectId,
        status_id: StatusId,
        name: StatusName,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    StatusRemoved {
        event_id: Id,
        project_id: ProjectId,
        status_id: StatusId,
        name: StatusName,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    DefaultDoneStatusChanged {
        event_id: Id,
        project_id: ProjectId,
        /// The new default done status.
        status_id: StatusId,
        name: StatusName,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl WorkflowEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::WorkflowCreated { event_id, .. }
            | Self::StatusAdded { event_id, .. }
            | Self::StatusRenamed { event_id, .. }
            | Self::StatusCategoryChanged { event_id, .. }
            | Self::StatusesReordered { event_id, .. }
            | Self::BoardColumnsConfigured { event_id, .. }
            | Self::BoardModeChanged { event_id, .. }
            | Self::StatusRetiring { event_id, .. }
            | Self::StatusRetirementCancelled { event_id, .. }
            | Self::StatusRemoved { event_id, .. }
            | Self::DefaultDoneStatusChanged { event_id, .. } => *event_id,
        }
    }

    /// The name of the event, as it is stored and shown.
    pub fn name(&self) -> &'static str {
        match self {
            Self::WorkflowCreated { .. } => "WorkflowCreated",
            Self::StatusAdded { .. } => "StatusAdded",
            Self::StatusRenamed { .. } => "StatusRenamed",
            Self::StatusCategoryChanged { .. } => "StatusCategoryChanged",
            Self::StatusesReordered { .. } => "StatusesReordered",
            Self::BoardColumnsConfigured { .. } => "BoardColumnsConfigured",
            Self::BoardModeChanged { .. } => "BoardModeChanged",
            Self::StatusRetiring { .. } => "StatusRetiring",
            Self::StatusRetirementCancelled { .. } => "StatusRetirementCancelled",
            Self::StatusRemoved { .. } => "StatusRemoved",
            Self::DefaultDoneStatusChanged { .. } => "DefaultDoneStatusChanged",
        }
    }

    pub fn project_id(&self) -> ProjectId {
        match self {
            Self::WorkflowCreated { project_id, .. }
            | Self::StatusAdded { project_id, .. }
            | Self::StatusRenamed { project_id, .. }
            | Self::StatusCategoryChanged { project_id, .. }
            | Self::StatusesReordered { project_id, .. }
            | Self::BoardColumnsConfigured { project_id, .. }
            | Self::BoardModeChanged { project_id, .. }
            | Self::StatusRetiring { project_id, .. }
            | Self::StatusRetirementCancelled { project_id, .. }
            | Self::StatusRemoved { project_id, .. }
            | Self::DefaultDoneStatusChanged { project_id, .. } => *project_id,
        }
    }

    /// Who did it.
    pub fn actor(&self) -> AccountId {
        match self {
            Self::WorkflowCreated { account_id, .. }
            | Self::StatusAdded { account_id, .. }
            | Self::StatusRenamed { account_id, .. }
            | Self::StatusCategoryChanged { account_id, .. }
            | Self::StatusesReordered { account_id, .. }
            | Self::BoardColumnsConfigured { account_id, .. }
            | Self::BoardModeChanged { account_id, .. }
            | Self::StatusRetiring { account_id, .. }
            | Self::StatusRetirementCancelled { account_id, .. }
            | Self::StatusRemoved { account_id, .. }
            | Self::DefaultDoneStatusChanged { account_id, .. } => *account_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::WorkflowCreated { occurred_at, .. }
            | Self::StatusAdded { occurred_at, .. }
            | Self::StatusRenamed { occurred_at, .. }
            | Self::StatusCategoryChanged { occurred_at, .. }
            | Self::StatusesReordered { occurred_at, .. }
            | Self::BoardColumnsConfigured { occurred_at, .. }
            | Self::BoardModeChanged { occurred_at, .. }
            | Self::StatusRetiring { occurred_at, .. }
            | Self::StatusRetirementCancelled { occurred_at, .. }
            | Self::StatusRemoved { occurred_at, .. }
            | Self::DefaultDoneStatusChanged { occurred_at, .. } => *occurred_at,
        }
    }
}
