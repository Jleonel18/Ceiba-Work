//! Plugins module (E11-4, D71): whether an organization is one person or a
//! team, and which of the plugins of Ceiba it wants.
//!
//! [`domain::Plugin`] is the catalogue: the one place a new plugin is added
//! to. The plugins themselves are crates apart, not in this module.

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
