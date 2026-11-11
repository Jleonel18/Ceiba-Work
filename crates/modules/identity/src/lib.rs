//! Identity module: accounts, sessions, team code and API tokens (epic E1).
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
