//! Email plugin (E15, D75): what a person did not read in the bell in time
//! goes to them by email, everything together.
//!
//! It is a plugin, not a module: it works only for the organizations that
//! chose it, and it reaches the rest of Ceiba only through the port
//! [`application::ports::Core`], which `ceiba-integration` implements with
//! the use cases of the modules and of the notifications plugin. Only what
//! each person prefers is its own storage.

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
