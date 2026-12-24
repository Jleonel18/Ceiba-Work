//! Pure domain of the projects module: aggregates, value objects,
//! invariants and domain events.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime.

mod events;
mod members;
mod membership;
mod project;
mod project_code;
mod references;
mod rules;
mod standing;
mod template;

pub use events::ProjectEvent;
pub use members::{
    MembersUpdate, MembersViolation, MembershipChange, keeps_an_admin, members_after,
    removes_an_admin,
};
pub use membership::{Membership, ProjectAction, Role};
pub use project::{
    Project, ProjectDescription, ProjectDescriptionViolation, ProjectDetails, ProjectId,
    ProjectKey, ProjectKeyViolation, ProjectName, ProjectNameViolation,
};
pub use project_code::{InvalidProjectCode, ProjectCode};
pub use references::{AccountId, OrganizationId};
pub use rules::ProjectRules;
pub use standing::OrganizationStanding;
pub use template::ProjectTemplate;
