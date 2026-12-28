//! The desktop application's HTTP bridge and local-mode router.

pub mod app;
pub mod backups;
pub mod bridge;
pub mod downloads;
pub mod navigation;
pub mod plugins;
pub mod texts;

#[cfg(not(windows))]
pub const DESKTOP_ORIGIN: &str = "ceiba://localhost";

#[cfg(windows)]
pub const DESKTOP_ORIGIN: &str = "http://ceiba.localhost";
