//! SQLite: the storage of the local mode, one database file per workspace.

mod access_token;
mod account;
mod ai;
mod backup;
mod email;
mod event_inbox;
mod github;
mod health;
mod issue;
mod known_device;
mod login_attempt;
mod notifications;
mod organization;
mod password_reset;
mod plugins;
mod project;
mod project_log;
mod saved_filter;
mod session;
mod sprint;
mod version;
mod workflow;
mod write_budget;

use std::path::Path;

use ceiba_identity::application::ports::StorageError;
use ceiba_kernel::Timestamp;
use ceiba_plugins::domain::InstalledPlugins;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row as _, SqlitePool};

pub use access_token::SqliteAccessTokenRepository;
pub use account::SqliteAccountRepository;
pub use ai::SqliteAiConnectionStore;
pub use backup::SqliteBackupError;
pub use email::SqlitePreferenceRepository;
pub use event_inbox::SqliteEventInbox;
pub use github::SqliteGitHubStore;
pub use health::SqliteStorageHealth;
pub use issue::SqliteIssueRepository;
pub use known_device::SqliteKnownDeviceRepository;
pub use login_attempt::SqliteLoginAttemptRepository;
pub use notifications::SqliteNotificationRepository;
pub use organization::SqliteOrganizationRepository;
pub use password_reset::SqlitePasswordResetRepository;
pub use plugins::SqlitePluginChoiceRepository;
pub use project::SqliteProjectRepository;
pub use project_log::SqliteProjectLog;
pub use saved_filter::SqliteSavedFilterRepository;
pub use session::SqliteSessionRepository;
pub use sprint::SqliteSprintRepository;
pub use version::SqliteVersionRepository;
pub use workflow::SqliteWorkflowRepository;
pub use write_budget::SqliteWriteBudget;

use crate::WRITER_QUESTION_CONNECTIONS;
use crate::error::storage_error;
use crate::rollback::{self, UndoMigrationError};

/// Versioned migrations of the SQLite dialect, embedded in the binary.
static MIGRATOR: Migrator = sqlx::migrate!("migrations/sqlite");

/// The scripts that undo a migration of this dialect, by its number
/// (`rollbacks/sqlite/`).
const ROLLBACKS: &[(i64, &str)] = &[
    (
        21,
        include_str!("../../rollbacks/sqlite/0021_issue_fields.sql"),
    ),
    (
        22,
        include_str!("../../rollbacks/sqlite/0022_issue_writer.sql"),
    ),
    (
        23,
        include_str!("../../rollbacks/sqlite/0023_issue_deleted.sql"),
    ),
    (
        24,
        include_str!("../../rollbacks/sqlite/0024_issue_comments.sql"),
    ),
    (
        25,
        include_str!("../../rollbacks/sqlite/0025_issue_watchers_history.sql"),
    ),
    (
        26,
        include_str!("../../rollbacks/sqlite/0026_write_budget.sql"),
    ),
    (27, include_str!("../../rollbacks/sqlite/0027_sprints.sql")),
    (
        28,
        include_str!("../../rollbacks/sqlite/0028_one_active_sprint.sql"),
    ),
    (
        29,
        include_str!("../../rollbacks/sqlite/0029_issue_rank.sql"),
    ),
    (
        30,
        include_str!("../../rollbacks/sqlite/0030_issue_sprint.sql"),
    ),
    (
        31,
        include_str!("../../rollbacks/sqlite/0031_issue_closed_sprint.sql"),
    ),
    (
        32,
        include_str!("../../rollbacks/sqlite/0032_local_account.sql"),
    ),
    (
        33,
        include_str!("../../rollbacks/sqlite/0033_ordered_dates.sql"),
    ),
    (
        34,
        include_str!("../../rollbacks/sqlite/0034_project_keys.sql"),
    ),
    (
        35,
        include_str!("../../rollbacks/sqlite/0035_plugin_choice.sql"),
    ),
    (
        36,
        include_str!("../../rollbacks/sqlite/0036_notification.sql"),
    ),
    (
        37,
        include_str!("../../rollbacks/sqlite/0037_access_token.sql"),
    ),
    (38, include_str!("../../rollbacks/sqlite/0038_github.sql")),
    (39, include_str!("../../rollbacks/sqlite/0039_email.sql")),
    (40, include_str!("../../rollbacks/sqlite/0040_ai.sql")),
    (
        41,
        include_str!("../../rollbacks/sqlite/0041_issue_dependency.sql"),
    ),
    (
        42,
        include_str!("../../rollbacks/sqlite/0042_project_plugin_off.sql"),
    ),
    (
        43,
        include_str!("../../rollbacks/sqlite/0043_ai_provider.sql"),
    ),
    (
        44,
        include_str!("../../rollbacks/sqlite/0044_attachment.sql"),
    ),
    (
        45,
        include_str!("../../rollbacks/sqlite/0045_project_template.sql"),
    ),
    (46, include_str!("../../rollbacks/sqlite/0046_versions.sql")),
    (
        47,
        include_str!("../../rollbacks/sqlite/0047_project_rules.sql"),
    ),
    (
        48,
        include_str!("../../rollbacks/sqlite/0048_saved_filters.sql"),
    ),
    (
        49,
        include_str!("../../rollbacks/sqlite/0049_project_activity.sql"),
    ),
    (
        50,
        include_str!("../../rollbacks/sqlite/0050_board_columns.sql"),
    ),
    (
        51,
        include_str!("../../rollbacks/sqlite/0051_column_limit.sql"),
    ),
    (
        52,
        include_str!("../../rollbacks/sqlite/0052_board_mode.sql"),
    ),
    (
        53,
        include_str!("../../rollbacks/sqlite/0053_ownership_transfer.sql"),
    ),
    (
        54,
        include_str!("../../rollbacks/sqlite/0054_member_departure.sql"),
    ),
];

/// Undoes migration `version` if it is the latest one applied and has a
/// script that undoes it, in one transaction with the removal of its row
/// from `_sqlx_migrations`, so that the release before it opens the
/// database again. Every instance of the server must be stopped first.
async fn undo(pool: &SqlitePool, version: i64) -> Result<(), UndoMigrationError> {
    let script =
        rollback::script(ROLLBACKS, version).ok_or(UndoMigrationError::NotUndoable { version })?;
    let known = MIGRATOR
        .iter()
        .find(|migration| {
            migration.version == version && migration.migration_type.is_up_migration()
        })
        .ok_or(UndoMigrationError::NotUndoable { version })?;
    let storage = |error: sqlx::Error| UndoMigrationError::Storage(storage_error(error));
    // A script may rebuild a table others refer to (`0032_local_account`),
    // which SQLite only allows with the references off; they are checked
    // all at once before committing instead. The pool has one connection,
    // so the setting is this undo's alone.
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(pool)
        .await
        .map_err(storage)?;
    let undone = undo_in_transaction(pool, version, script, &known.checksum).await;
    // Best effort: the connection is closed right after the undo anyway.
    let _ = sqlx::query("PRAGMA foreign_keys = ON").execute(pool).await;
    undone
}

/// The undo itself, with the references off: the script, then every
/// reference checked, then the row of the migration removed, all in one
/// transaction.
async fn undo_in_transaction(
    pool: &SqlitePool,
    version: i64,
    script: &'static str,
    known_checksum: &[u8],
) -> Result<(), UndoMigrationError> {
    let storage = |error: sqlx::Error| UndoMigrationError::Storage(storage_error(error));
    // Exclusive: nothing else reads or writes the file meanwhile.
    let mut transaction = pool.begin_with("BEGIN EXCLUSIVE").await.map_err(storage)?;
    let applied = sqlx::query("SELECT version, checksum FROM _sqlx_migrations WHERE success")
        .fetch_all(&mut *transaction)
        .await
        .map_err(storage)?
        .iter()
        .map(|row| Ok((row.try_get("version")?, row.try_get("checksum")?)))
        .collect::<Result<Vec<(i64, Vec<u8>)>, sqlx::Error>>()
        .map_err(storage)?;
    rollback::check_applied(version, &applied, known_checksum)?;
    sqlx::raw_sql(script)
        .execute(&mut *transaction)
        .await
        .map_err(storage)?;
    // Nothing is committed with a reference that finds no row.
    let broken = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&mut *transaction)
        .await
        .map_err(storage)?;
    if !broken.is_empty() {
        return Err(UndoMigrationError::Storage(storage_error(format!(
            "undoing migration {version} would leave {} reference(s) without their row",
            broken.len()
        ))));
    }
    sqlx::query("DELETE FROM _sqlx_migrations WHERE version = ?1")
        .bind(version)
        .execute(&mut *transaction)
        .await
        .map_err(storage)?;
    transaction.commit().await.map_err(storage)
}

/// An open SQLite database with its schema up to date.
#[derive(Debug, Clone)]
pub struct SqliteStorage {
    pool: SqlitePool,
    writer_questions: SqlitePool,
    /// The plugins of this installation (E11-1).
    plugins: InstalledPlugins,
}

impl SqliteStorage {
    /// The main pool, only for adapter tests that need to hold a transaction
    /// open while exercising another connection to the same storage.
    #[cfg(feature = "testing")]
    #[doc(hidden)]
    pub fn main_pool_for_testing(&self) -> &SqlitePool {
        &self.pool
    }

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
            .connect_with(options.clone())
            .await
            .map_err(storage_error)?;

        MIGRATOR.run(&pool).await.map_err(storage_error)?;
        let writer_questions = SqlitePoolOptions::new()
            .max_connections(WRITER_QUESTION_CONNECTIONS)
            .connect_with(options)
            .await
            .map_err(storage_error)?;
        Ok(Self {
            pool,
            writer_questions,
            plugins: InstalledPlugins::default(),
        })
    }

    /// Opens an existing database file, without migrating it, and undoes
    /// migration `version` (see [`undo`]): the way back to the release
    /// before it without restoring a copy. Nothing else may have the file
    /// open.
    pub async fn undo_migration(path: &Path, version: i64) -> Result<(), UndoMigrationError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(false)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(|error| UndoMigrationError::Storage(storage_error(error)))?;
        let storage = |error: sqlx::Error| UndoMigrationError::Storage(storage_error(error));
        // Leaving WAL is refused while another connection has the file
        // open, and then the mode stays as it was: that tells that the app
        // is still using the database. In WAL, an exclusive transaction
        // would not keep its readers out.
        let mode: Option<String> = match sqlx::query_scalar("PRAGMA journal_mode = DELETE")
            .fetch_one(&pool)
            .await
        {
            Ok(mode) => Some(mode),
            // SQLITE_BUSY: another connection holds the file.
            Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("5") => None,
            Err(error) => {
                pool.close().await;
                return Err(storage(error));
            }
        };
        let undone = if mode.is_some_and(|mode| mode.eq_ignore_ascii_case("delete")) {
            let undone = undo(&pool, version).await;
            // Back to WAL, best effort: whatever happened, the answer is the
            // one of the undo, so a migration undone is never reported as
            // nothing changed. If this fails, the app sets WAL again when it
            // opens the database.
            let _ = sqlx::query("PRAGMA journal_mode = WAL")
                .execute(&pool)
                .await;
            undone
        } else {
            Err(UndoMigrationError::InUse { connections: 1 })
        };
        pool.close().await;
        undone
    }

    /// Writes a copy of the database file `database` to `file`, which is
    /// empty or does not exist, while the application works (E13-4, D70).
    /// It is not migrated, and only a whole copy counts.
    pub async fn back_up(database: &Path, file: &Path) -> Result<(), SqliteBackupError> {
        backup::back_up(database, file).await
    }

    /// Whether [`Self::open`] would migrate the data `database` already
    /// holds: the moment to back it up.
    pub async fn needs_migration(database: &Path) -> Result<bool, SqliteBackupError> {
        backup::needs_migration(database).await
    }

    /// Checks `backup` and leaves it ready to take the place of `database`,
    /// which does not change until [`Self::finish_restore`].
    pub async fn prepare_restore(database: &Path, backup: &Path) -> Result<(), SqliteBackupError> {
        backup::prepare_restore(database, backup).await
    }

    /// Puts the backup of [`Self::prepare_restore`] in the place of
    /// `database`, which nothing may have open, after copying what was there
    /// to `keep`. Answers whether there was one to put.
    pub async fn finish_restore(database: &Path, keep: &Path) -> Result<bool, SqliteBackupError> {
        backup::finish_restore(database, keep).await
    }

    pub fn accounts(&self) -> SqliteAccountRepository {
        SqliteAccountRepository::new(self.pool.clone())
    }

    /// The budgets of writes of the accounts (D51), shared by everyone
    /// using this database.
    pub fn write_budget(&self) -> SqliteWriteBudget {
        SqliteWriteBudget::new(self.pool.clone())
    }

    /// Checks the main database pool without reading or writing application data (D65).
    pub fn health(&self) -> SqliteStorageHealth {
        SqliteStorageHealth::new(self.pool.clone())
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

    /// What each organization uses Ceiba for and its plugins (E11-4).
    pub fn plugin_choices(&self) -> SqlitePluginChoiceRepository {
        SqlitePluginChoiceRepository::new(self.pool.clone(), self.plugins.clone())
    }

    /// The notifications of the bell (E9-1).
    pub fn notifications(&self) -> SqliteNotificationRepository {
        SqliteNotificationRepository::new(self.pool.clone())
    }

    /// What each person prefers of the emails (E15-3).
    pub fn email_preferences(&self) -> SqlitePreferenceRepository {
        SqlitePreferenceRepository::new(self.pool.clone())
    }

    /// The provider of artificial intelligence of each organization (E14-2).
    pub fn ai_connections(&self) -> SqliteAiConnectionStore {
        SqliteAiConnectionStore::new(self.pool.clone())
    }

    /// The repositories of GitHub and what names each issue (E12-1).
    pub fn github(&self) -> SqliteGitHubStore {
        SqliteGitHubStore::new(self.pool.clone())
    }

    /// The personal tokens (E1-12).
    pub fn access_tokens(&self) -> SqliteAccessTokenRepository {
        SqliteAccessTokenRepository::new(self.pool.clone())
    }

    pub fn sessions(&self) -> SqliteSessionRepository {
        SqliteSessionRepository::new(self.pool.clone())
    }

    /// The versions of each project and their events (E7-1).
    pub fn versions(&self) -> SqliteVersionRepository {
        SqliteVersionRepository::new(self.pool.clone())
    }

    /// What happened in each project (E10-2). It only reads.
    pub fn project_log(&self) -> SqliteProjectLog {
        SqliteProjectLog::new(self.pool.clone())
    }

    /// The saved filters of each project and their events (E8-2).
    pub fn saved_filters(&self) -> SqliteSavedFilterRepository {
        SqliteSavedFilterRepository::new(self.pool.clone())
    }

    /// The sprints of each project and their events (E6-1).
    pub fn sprints(&self) -> SqliteSprintRepository {
        SqliteSprintRepository::new(self.pool.clone())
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

    /// The same database, read through the pool reserved for questions
    /// about who may write issues (D46). In WAL mode, readers do not wait
    /// for the writer, so a question can finish while saves wait for the
    /// single SQLite write lock.
    pub fn for_writer_questions(&self) -> Self {
        Self {
            pool: self.writer_questions.clone(),
            writer_questions: self.writer_questions.clone(),
            plugins: self.plugins.clone(),
        }
    }

    /// The same storage on an installation with only those plugins (E11-1):
    /// no other works, whatever each organization chose. Unless told, with
    /// all of them.
    #[must_use]
    pub fn with_plugins(self, plugins: InstalledPlugins) -> Self {
        Self { plugins, ..self }
    }

    /// Closes every connection. Dropping the storage closes them too, but in
    /// the background; this waits until it is done.
    pub async fn close(self) {
        self.pool.close().await;
        self.writer_questions.close().await;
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
