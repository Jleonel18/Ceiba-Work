//! Pure domain of the insights module: what happened in a project and what
//! the reports make of it.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime. It
//! owns nothing that changes: it reads what the other modules left written.

mod activity;
mod change;
mod references;
mod reports;

pub use activity::{Activity, BoardMode, Happening, IssueRef, IssueType, Role, StatusGroup};
pub use change::{Change, ProjectChange, SprintPlan, Status};
pub use references::{AccountId, IssueId, OrganizationId, ProjectId, SprintId, StatusId};
pub use reports::{
    Burndown, BurndownStep, Distribution, Progress, Reports, SprintNotStarted, SprintVelocity,
    StartedSprint, StatusShare, VELOCITY_SPRINTS, Work,
};
