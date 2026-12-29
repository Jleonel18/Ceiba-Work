//! Pure domain of the insights module: what happened in a project.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime. It
//! owns nothing that changes: it reads what the other modules left written.

mod activity;
mod references;

pub use activity::{Activity, Happening, IssueRef, IssueType, Role, StatusGroup};
pub use references::{AccountId, IssueId, OrganizationId, ProjectId};
