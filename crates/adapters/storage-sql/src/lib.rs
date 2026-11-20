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
mod session_row;
#[cfg(feature = "sqlite")]
pub mod sqlite;
#[cfg(any(feature = "sqlite", feature = "postgres"))]
mod workflow_row;

/// How long the save of a change of a workflow may take, from the start of
/// its transaction to its commit, in both engines. A save that has not
/// committed by then is abandoned and rolled back, and answers a storage
/// error. The workflow module only starts saving the removal of a status
/// with [`ceiba_workflow::application::REMOVAL_SAVE_MARGIN`] of its
/// reservation left, more than this limit, so a removal always commits
/// while its reservation holds (D41).
#[cfg(any(feature = "sqlite", feature = "postgres"))]
pub const WORKFLOW_SAVE_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

#[cfg(all(test, any(feature = "sqlite", feature = "postgres")))]
mod tests {
    #[test]
    fn a_removal_commits_while_its_reservation_holds() {
        assert!(super::WORKFLOW_SAVE_LIMIT < ceiba_workflow::application::REMOVAL_SAVE_MARGIN);
    }
}
