//! Pure domain of the workflow module: the workflow of each project, its
//! statuses and their groups, the default done status and the board.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime.

mod events;
mod references;
mod status;
mod template;
mod workflow;

pub use events::WorkflowEvent;
pub use references::{AccountId, OrganizationId, ProjectId};
pub use status::{
    ColumnName, RetirementMark, Status, StatusCategory, StatusId, StatusName, StatusNameViolation,
};
pub use template::{BoardMode, WorkflowTemplate};
pub use workflow::{
    Board, BoardColumn, BrokenColumns, Change, ColumnLayout, ColumnRun, ConfiguredColumn, WipLimit,
    Workflow, WorkflowViolation,
};
