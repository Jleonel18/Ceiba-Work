//! GitHub plugin (E12, D74): connects a project with its repositories and
//! shows in each issue the branches, commits and pull requests that name it.
//!
//! It is a plugin, not a module: it works only for the organizations that
//! chose it, and it reaches the rest of Ceiba only through the port
//! [`application::ports::Core`], which `ceiba-integration` implements with
//! the use cases of the modules. It asks GitHub every few minutes instead
//! of waiting to be called, so it works on a desktop too. What it knows is
//! its own storage: a copy that GitHub can always fill again.

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
