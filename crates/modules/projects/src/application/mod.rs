//! Application layer of the projects module: one use case per user story
//! action (input ports) plus the output ports they need.
//!
//! Authorization happens here. Organizations belong to the identity
//! module, so whether an actor may do something in one is asked through
//! the [`ports::OrganizationAccess`] port, which the composition root
//! implements with identity's `CheckOrganizationPermission` (D24).

mod create_project;
mod list_my_projects;
mod open_project;
pub mod ports;

pub use create_project::{CreateProject, CreateProjectCommand, CreateProjectError};
pub use list_my_projects::{ListMyProjects, ListMyProjectsError, ProjectSummary};
pub use open_project::{OpenProject, OpenProjectError, OpenedProject};
