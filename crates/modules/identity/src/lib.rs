//! Identity module: accounts, organizations, sessions, team code and API
//! tokens (epics E1 and E18).
//!
//! Hexagonal layout, dependencies pointing inwards:
//!
//! ```text
//! domain  <-  application (use cases + ports)  <-  adapters  <-  apps
//! ```
//!
//! Adapters (SQL storage, HTTP) live in their own crates under
//! `crates/adapters/`, never here.

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
