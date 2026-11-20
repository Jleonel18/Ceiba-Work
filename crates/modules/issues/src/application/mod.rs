//! Application layer of the issues module: the use cases plus the output
//! ports they need.
//!
//! Authorization happens here. Projects belong to the projects module, so
//! whether an actor may write in a project is asked through the
//! [`ports::ProjectAccess`] port, which the composition root implements
//! with `CheckProjectPermission` (D26, D40).

mod create;
pub mod ports;
mod retirement;

pub use create::{CreateIssue, CreateIssueCommand, CreateIssueError, CreatedIssue};
pub use retirement::{
    ConfirmStatusRetirement, ReleaseStatusRetirement, ReserveStatusRetirement,
    ReserveStatusRetirementError, ReservedRetirement,
};
