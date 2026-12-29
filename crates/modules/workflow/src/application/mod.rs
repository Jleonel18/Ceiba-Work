//! Application layer of the workflow module: the use cases plus the output
//! ports they need.
//!
//! Authorization happens here. Projects belong to the projects module, so
//! whether an actor may see or configure a project is asked through the
//! [`ports::ProjectAccess`] port, which the composition root implements with
//! `CheckProjectPermission` (D26). Every use case asks through one function
//! (`authorization::authorize`).

mod authorization;
mod board_mode;
mod configure;
mod done_statuses;
mod find_status;
mod initial_status;
pub mod ports;
mod prepare;
mod removal;
mod view;

pub use board_mode::FindBoardMode;
pub use configure::{ConfigureWorkflow, ConfigureWorkflowError, WorkflowChange};
pub use done_statuses::FindDoneStatuses;
pub use find_status::FindStatus;
pub use initial_status::FindInitialStatus;
pub use prepare::{PrepareProjectWorkflow, ProjectCreatedNotice};
pub use removal::{
    REMOVAL_ATTEMPTS, RemovalOutcome, ResumeStatusRemoval, ResumeStatusRemovalError,
};
pub use view::{ViewWorkflow, ViewWorkflowError};
