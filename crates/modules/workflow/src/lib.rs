//! Workflow module: the statuses of each project, their groups, the default
//! done status and the board (epic E5).
//!
//! Hexagonal layout, dependencies pointing inwards:
//!
//! ```text
//! domain  <-  application (use cases + ports)  <-  adapters  <-  apps
//! ```
//!
//! It never imports the domain of another module. Projects belong to the
//! projects module: the workflow of a project is prepared when its
//! `ProjectCreated` event arrives, and what an account may do in a project
//! is asked through the [`application::ports::ProjectAccess`] port, which
//! the composition root implements with the projects module's
//! `CheckProjectPermission` (D26, D37).

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
