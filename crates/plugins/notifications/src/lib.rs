//! Notifications plugin (E9, D72): tells each person what happened in the
//! issues they follow, in the bell.
//!
//! It is a plugin, not a module: it works only for the organizations that
//! chose it, and it reaches the rest of Ceiba only through the port
//! [`application::ports::Core`], which `ceiba-integration` implements with
//! the use cases of the modules. Its notifications are its own storage.

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
