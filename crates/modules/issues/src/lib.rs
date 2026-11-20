//! Issues module: the epics, stories, tasks, bugs and subtasks of each
//! project, their keys and their hierarchy (epic E4).
//!
//! Hexagonal layout, dependencies pointing inwards:
//!
//! ```text
//! domain  <-  application (use cases + ports)  <-  adapters  <-  apps
//! ```
//!
//! It never imports the domain of another module (D40). What an account may
//! do in a project, and the key of the project, are asked through the
//! [`application::ports::ProjectAccess`] port, which the composition root
//! implements with the projects module's `CheckProjectPermission` (D26);
//! the status a new issue starts in is asked through the
//! [`application::ports::InitialStatus`] port, which it implements with a
//! query of the workflow module.

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
