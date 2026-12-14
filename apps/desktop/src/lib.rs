//! The desktop application's HTTP bridge and local-mode router.

pub mod app;
pub mod bridge;
pub mod navigation;

#[cfg(not(windows))]
pub const DESKTOP_ORIGIN: &str = "ceiba://localhost";

#[cfg(windows)]
pub const DESKTOP_ORIGIN: &str = "http://ceiba.localhost";
