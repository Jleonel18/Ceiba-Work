//! Projects module: projects, memberships, roles, templates and project
//! rules (epics E2 and E3).
//!
//! Hexagonal layout, dependencies pointing inwards:
//!
//! ```text
//! domain  <-  application (use cases + ports)  <-  adapters  <-  apps
//! ```
//!
//! It never imports the domain of another module. Accounts and
//! organizations belong to the identity module: here they are only
//! identifiers, and what an account may do in an organization is asked
//! through the [`application::ports::OrganizationAccess`] port (D24).

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
