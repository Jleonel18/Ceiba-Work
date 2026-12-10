//! SQL storage adapters: implement the repository ports of the modules on
//! SQLite (local mode) and PostgreSQL (server).
//!
//! Both engines share the same logical schema, with migrations per dialect
//! under `migrations/`. Engine-specific SQL never leaves this crate. Each
//! engine is behind its own cargo feature.

#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod account_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod error;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod event_decode;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod event_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod issue_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod known_device_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod login_attempt_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod organization_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod password_reset_row;
#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod project_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod rollback;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod sprint_row;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
pub use rollback::UndoMigrationError;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod session_row;
#[cfg(feature = "sqlite")]
pub mod sqlite;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod workflow_row;
