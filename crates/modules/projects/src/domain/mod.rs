//! Pure domain of the projects module: aggregates, value objects,
//! invariants and domain events.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime.

mod events;
mod membership;
mod project;
mod references;
mod template;

pub use events::ProjectEvent;
pub use membership::{Membership, Role};
pub use project::{
    Project, ProjectId, ProjectKey, ProjectKeyViolation, ProjectName, ProjectNameViolation,
};
pub use references::{AccountId, OrganizationId};
pub use template::ProjectTemplate;
