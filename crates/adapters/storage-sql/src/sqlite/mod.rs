//! SQLite: the storage of the local mode, one database file per workspace.

mod account;
mod event_inbox;
mod issue;
mod known_device;
mod login_attempt;
mod organization;
mod password_reset;
mod project;
mod session;
mod workflow;

use std::path::Path;

use ceiba_identity::application::ports::StorageError;
use ceiba_kernel::Timestamp;
use sqlx::SqlitePool;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

pub use account::SqliteAccountRepository;
pub use event_inbox::SqliteEventInbox;
pub use issue::SqliteIssueRepository;
pub use known_device::SqliteKnownDeviceRepository;
pub use login_attempt::SqliteLoginAttemptRepository;
pub use organization::SqliteOrganizationRepository;
pub use password_reset::SqlitePasswordResetRepository;
pub use project::SqliteProjectRepository;
pub use session::SqliteSessionRepository;
pub use workflow::SqliteWorkflowRepository;

use crate::error::storage_error;

/// Versioned migrations of the SQLite dialect, embedded in the binary.
static MIGRATOR: Migrator = sqlx::migrate!("migrations/sqlite");

/// An open SQLite database with its schema up to date.
#[derive(Debug, Clone)]
pub struct SqliteStorage {
    pool: SqlitePool,
}

impl SqliteStorage {
    /// Opens the database file, creating it if it does not exist, and applies
    /// the pending migrations. It refuses a database whose schema is newer
    /// than the one this version knows.
    pub async fn open(path: &Path) -> Result<Self, StorageError> {
        create_private_file(path).map_err(storage_error)?;

        let options = SqliteConnectOptions::new()
            .filename(path)
            // Enforce the references between tables.
            .foreign_keys(true)
            // Write-ahead log: survives a power cut without a half-written
            // database, and readers do not block the writer.
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .connect_with(options)
            .await
            .map_err(storage_error)?;

        MIGRATOR.run(&pool).await.map_err(storage_error)?;
        Ok(Self { pool })
    }

    pub fn accounts(&self) -> SqliteAccountRepository {
        SqliteAccountRepository::new(self.pool.clone())
    }

    /// The stored identity events and what each subscriber has handled of
    /// them (D29), in the same database as [`Self::accounts`].
    pub fn event_inbox(&self) -> SqliteEventInbox {
        SqliteEventInbox::new(self.pool.clone())
    }

    /// The known devices of each account (E1-11), with their events, in
    /// the same database as [`Self::accounts`], whose accounts they refer
    /// to.
    pub fn known_devices(&self) -> SqliteKnownDeviceRepository {
        SqliteKnownDeviceRepository::new(self.pool.clone())
    }

    /// The login attempts of each username (E1-11). They belong to
    /// usernames, not accounts, so they refer to nothing else.
    pub fn login_attempts(&self) -> SqliteLoginAttemptRepository {
        SqliteLoginAttemptRepository::new(self.pool.clone())
    }

    /// The organizations and members of the same database as
    /// [`Self::accounts`]: founding and registering store accounts too.
    pub fn organizations(&self) -> SqliteOrganizationRepository {
        SqliteOrganizationRepository::new(self.pool.clone())
    }

    pub fn password_resets(&self) -> SqlitePasswordResetRepository {
        SqlitePasswordResetRepository::new(self.pool.clone())
    }

    /// The projects and memberships of the same database as
    /// [`Self::organizations`], whose organizations and accounts they refer
    /// to.
    pub fn projects(&self) -> SqliteProjectRepository {
        SqliteProjectRepository::new(self.pool.clone())
    }

    pub fn sessions(&self) -> SqliteSessionRepository {
        SqliteSessionRepository::new(self.pool.clone())
    }

    /// The issues of each project, their numbers and the decisions about
    /// the statuses being removed (E4-1, D40, D42). They refer to projects,
    /// organizations, statuses and accounts only by their identifiers.
    pub fn issues(&self) -> SqliteIssueRepository {
        SqliteIssueRepository::new(self.pool.clone())
    }

    /// The workflows of each project and their statuses (E5-1). They refer
    /// to projects and organizations only by their identifiers (D37).
    pub fn workflows(&self) -> SqliteWorkflowRepository {
        SqliteWorkflowRepository::new(self.pool.clone())
    }

    /// Closes every connection. Dropping the storage closes them too, but in
    /// the background; this waits until it is done.
    pub async fn close(self) {
        self.pool.close().await;
    }
}

/// Instants are stored as text in UTC, always with milliseconds, so they
/// sort as text: `2026-11-10T15:00:00.000Z`.
fn timestamp_to_text(timestamp: Timestamp) -> String {
    let instant = timestamp.as_utc_date_time();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        instant.year(),
        instant.month() as u8,
        instant.day(),
        instant.hour(),
        instant.minute(),
        instant.second(),
        instant.millisecond(),
    )
}

fn timestamp_from_text(text: &str) -> Result<Timestamp, StorageError> {
    Timestamp::parse_rfc3339(text)
        .map_err(|_| storage_error(format!("stored instant {text:?} is not valid")))
}

/// Creates the database file readable and writable by its owner only, so no
/// other user of the machine can read it. An existing file is left as it is.
fn create_private_file(path: &Path) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map(|_file| ())
}
