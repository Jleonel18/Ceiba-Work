//! PostgreSQL: the storage of the server, self-hosted or in the cloud.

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

use ceiba_identity::application::ports::StorageError;
use ceiba_kernel::Timestamp;
use ceiba_plugins::domain::InstalledPlugins;
use sqlx::migrate::Migrator;
use std::str::FromStr;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgPool, Row as _};
use time::OffsetDateTime;

pub use access_token::PostgresAccessTokenRepository;
pub use account::PostgresAccountRepository;
pub use ai::PostgresAiConnectionStore;
pub use backup::{BackupError, BackupSummary, check_backup};
pub use email::PostgresPreferenceRepository;
pub use event_inbox::PostgresEventInbox;
pub use github::PostgresGitHubStore;
pub use health::PostgresStorageHealth;
pub use issue::PostgresIssueRepository;
pub use known_device::PostgresKnownDeviceRepository;
pub use login_attempt::PostgresLoginAttemptRepository;
pub use notifications::PostgresNotificationRepository;
pub use organization::PostgresOrganizationRepository;
pub use password_reset::PostgresPasswordResetRepository;
pub use plugins::PostgresPluginChoiceRepository;
pub use project::PostgresProjectRepository;
pub use project_log::PostgresProjectLog;
pub use saved_filter::PostgresSavedFilterRepository;
pub use session::PostgresSessionRepository;
pub use sprint::PostgresSprintRepository;
pub use version::PostgresVersionRepository;
pub use workflow::PostgresWorkflowRepository;
pub use write_budget::PostgresWriteBudget;

use crate::WRITER_QUESTION_CONNECTIONS;
use crate::error::storage_error;
use crate::rollback::{self, UndoMigrationError};

/// Versioned migrations of the PostgreSQL dialect, embedded in the binary.
static MIGRATOR: Migrator = sqlx::migrate!("migrations/postgres");

/// The name of the application of the connections of the server
/// (`application_name` in PostgreSQL), so an operator recognizes them.
pub const SERVER_APPLICATION: &str = "ceiba-server";

/// The key of the advisory lock the migrator of sqlx takes on a database
/// while it migrates it: the same computation as `sqlx-postgres` (the
/// CRC-32 of the name of the database times a constant), so that undoing a
/// migration and a migration at startup never run at the same time.
fn migrate_lock_id(database: &str) -> i64 {
    0x3d32_ad9e * i64::from(crc32(database.as_bytes()))
}

/// CRC-32 (ISO-HDLC, the one of zip and Ethernet), bit by bit: it runs once
/// per undo, so a table is not worth it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// The scripts that undo a migration of this dialect, by its number
/// (`rollbacks/postgres/`).
const ROLLBACKS: &[(i64, &str)] = &[
    (
        21,
        include_str!("../../rollbacks/postgres/0021_issue_fields.sql"),
    ),
    (
        22,
        include_str!("../../rollbacks/postgres/0022_issue_writer.sql"),
    ),
    (
        23,
        include_str!("../../rollbacks/postgres/0023_issue_deleted.sql"),
    ),
    (
        24,
        include_str!("../../rollbacks/postgres/0024_issue_comments.sql"),
    ),
    (
        25,
        include_str!("../../rollbacks/postgres/0025_issue_watchers_history.sql"),
    ),
    (
        26,
        include_str!("../../rollbacks/postgres/0026_write_budget.sql"),
    ),
    (
        27,
        include_str!("../../rollbacks/postgres/0027_sprints.sql"),
    ),
    (
        28,
        include_str!("../../rollbacks/postgres/0028_one_active_sprint.sql"),
    ),
    (
        29,
        include_str!("../../rollbacks/postgres/0029_issue_rank.sql"),
    ),
    (
        30,
        include_str!("../../rollbacks/postgres/0030_issue_sprint.sql"),
    ),
    (
        31,
        include_str!("../../rollbacks/postgres/0031_issue_closed_sprint.sql"),
    ),
    (
        32,
        include_str!("../../rollbacks/postgres/0032_local_account.sql"),
    ),
    (
        33,
        include_str!("../../rollbacks/postgres/0033_ordered_dates.sql"),
    ),
    (
        34,
        include_str!("../../rollbacks/postgres/0034_project_keys.sql"),
    ),
    (
        35,
        include_str!("../../rollbacks/postgres/0035_plugin_choice.sql"),
    ),
    (
        36,
        include_str!("../../rollbacks/postgres/0036_notification.sql"),
    ),
    (
        37,
        include_str!("../../rollbacks/postgres/0037_access_token.sql"),
    ),
    (38, include_str!("../../rollbacks/postgres/0038_github.sql")),
    (39, include_str!("../../rollbacks/postgres/0039_email.sql")),
    (40, include_str!("../../rollbacks/postgres/0040_ai.sql")),
    (
        41,
        include_str!("../../rollbacks/postgres/0041_issue_dependency.sql"),
    ),
    (
        42,
        include_str!("../../rollbacks/postgres/0042_project_plugin_off.sql"),
    ),
    (
        43,
        include_str!("../../rollbacks/postgres/0043_ai_provider.sql"),
    ),
    (
        44,
        include_str!("../../rollbacks/postgres/0044_attachment.sql"),
    ),
    (
        45,
        include_str!("../../rollbacks/postgres/0045_project_template.sql"),
    ),
    (
        46,
        include_str!("../../rollbacks/postgres/0046_versions.sql"),
    ),
    (
        47,
        include_str!("../../rollbacks/postgres/0047_project_rules.sql"),
    ),
    (
        48,
        include_str!("../../rollbacks/postgres/0048_saved_filters.sql"),
    ),
    (
        49,
        include_str!("../../rollbacks/postgres/0049_project_activity.sql"),
    ),
    (
        50,
        include_str!("../../rollbacks/postgres/0050_board_columns.sql"),
    ),
    (
        51,
        include_str!("../../rollbacks/postgres/0051_column_limit.sql"),
    ),
    (
        52,
        include_str!("../../rollbacks/postgres/0052_board_mode.sql"),
    ),
    (
        53,
        include_str!("../../rollbacks/postgres/0053_ownership_transfer.sql"),
    ),
    (
        54,
        include_str!("../../rollbacks/postgres/0054_member_departure.sql"),
    ),
];

/// Undoes migration `version` if it is the latest one applied and has a
/// script that undoes it, in one transaction with the removal of its row
/// from `_sqlx_migrations`, so that the release before it opens the
/// database again. Every instance of the server must be stopped first.
async fn undo(pool: &PgPool, version: i64) -> Result<(), UndoMigrationError> {
    let script =
        rollback::script(ROLLBACKS, version).ok_or(UndoMigrationError::NotUndoable { version })?;
    let known = MIGRATOR
        .iter()
        .find(|migration| {
            migration.version == version && migration.migration_type.is_up_migration()
        })
        .ok_or(UndoMigrationError::NotUndoable { version })?;
    let storage = |error: sqlx::Error| UndoMigrationError::Storage(storage_error(error));
    let mut transaction = pool.begin().await.map_err(storage)?;
    // First: the lock the migrator of sqlx takes while it migrates, so a
    // server starting now waits for this, and this for a migration under
    // way.
    let database: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&mut *transaction)
        .await
        .map_err(storage)?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(migrate_lock_id(&database))
        .execute(&mut *transaction)
        .await
        .map_err(storage)?;
    // Nothing else may be using the database: a server would go on with a
    // schema its binary does not expect, whatever its version or the name
    // of its connections. Every other client connection counts, not only
    // the ones named [`SERVER_APPLICATION`]. The type of a connection of
    // another role is hidden without the privileges to read statistics: it
    // counts too, since it could be a server.
    let connections: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database()
           AND (backend_type = 'client backend' OR backend_type IS NULL)
           AND pid <> pg_backend_pid()",
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(storage)?;
    if connections > 0 {
        return Err(UndoMigrationError::InUse { connections });
    }
    let applied = sqlx::query("SELECT version, checksum FROM _sqlx_migrations WHERE success")
        .fetch_all(&mut *transaction)
        .await
        .map_err(storage)?
        .iter()
        .map(|row| Ok((row.try_get("version")?, row.try_get("checksum")?)))
        .collect::<Result<Vec<(i64, Vec<u8>)>, sqlx::Error>>()
        .map_err(storage)?;
    rollback::check_applied(version, &applied, &known.checksum)?;
    sqlx::raw_sql(script)
        .execute(&mut *transaction)
        .await
        .map_err(storage)?;
    sqlx::query("DELETE FROM _sqlx_migrations WHERE version = $1")
        .bind(version)
        .execute(&mut *transaction)
        .await
        .map_err(storage)?;
    transaction.commit().await.map_err(storage)
}

/// A pool of connections to a PostgreSQL database with its schema up to date.
#[derive(Debug, Clone)]
pub struct PostgresStorage {
    pool: PgPool,
    /// A small pool of its own for the questions about who may write
    /// issues (D46): a refresh of the copy of the writers, by the reaction
    /// or by creating and editing, holds the lock of the project on a
    /// connection of `pool` while it asks, and the saves waiting for that
    /// lock hold connections of `pool` too. Asking on these never waits for
    /// them.
    writer_questions: PgPool,
    /// The plugins of this installation (E11-1).
    plugins: InstalledPlugins,
}

impl PostgresStorage {
    /// Connects to the database of a `postgres://` URL and applies the
    /// pending migrations. It refuses a database whose schema is newer than
    /// the one this version knows.
    pub async fn connect(url: &str) -> Result<Self, StorageError> {
        // Named, so that undoing a migration sees that a server is using
        // the database.
        let options = PgConnectOptions::from_str(url)
            .map_err(storage_error)?
            .application_name(SERVER_APPLICATION);
        let pool = PgPoolOptions::new()
            .connect_with(options.clone())
            .await
            .map_err(storage_error)?;
        MIGRATOR.run(&pool).await.map_err(storage_error)?;
        let writer_questions = PgPoolOptions::new()
            .max_connections(WRITER_QUESTION_CONNECTIONS)
            .connect_lazy_with(options);
        Ok(Self {
            pool,
            writer_questions,
            plugins: InstalledPlugins::default(),
        })
    }

    /// Connects to the database of a `postgres://` URL, without migrating
    /// it, and undoes migration `version` (see [`undo`]): the way back to
    /// the release before it without restoring a copy. Every instance of
    /// the server must be stopped first.
    pub async fn undo_migration(url: &str, version: i64) -> Result<(), UndoMigrationError> {
        let storage = |error: sqlx::Error| UndoMigrationError::Storage(storage_error(error));
        let options = PgConnectOptions::from_str(url)
            .map_err(storage)?
            .application_name("ceiba-server undo-migration");
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(storage)?;
        let undone = undo(&pool, version).await;
        pool.close().await;
        undone
    }

    /// Writes a backup of the database of a `postgres://` URL to `out`
    /// (E13-4), on a connection of its own, without migrating it and while
    /// the server works.
    pub async fn back_up(
        url: &str,
        out: &mut (impl std::io::Write + Send),
    ) -> Result<BackupSummary, BackupError> {
        backup::back_up(url, out).await
    }

    /// Restores a backup into the database of a `postgres://` URL, which
    /// must be empty, and brings its schema up to date (E13-4). `open`
    /// opens the backup from its start; it is checked whole before anything
    /// is written.
    pub async fn restore<R: std::io::BufRead + Send>(
        url: &str,
        open: impl Fn() -> std::io::Result<R>,
    ) -> Result<BackupSummary, BackupError> {
        backup::restore(url, open).await
    }

    pub fn accounts(&self) -> PostgresAccountRepository {
        PostgresAccountRepository::new(self.pool.clone())
    }

    /// The budgets of writes of the accounts (D51), shared by everyone
    /// using this database.
    pub fn write_budget(&self) -> PostgresWriteBudget {
        PostgresWriteBudget::new(self.pool.clone())
    }

    /// Checks the main database pool without reading or writing application data (D65).
    pub fn health(&self) -> PostgresStorageHealth {
        PostgresStorageHealth::new(self.pool.clone())
    }

    /// The stored identity events and what each subscriber has handled of
    /// them (D29), in the same database as [`Self::accounts`].
    pub fn event_inbox(&self) -> PostgresEventInbox {
        PostgresEventInbox::new(self.pool.clone())
    }

    /// The known devices of each account (E1-11), with their events, in
    /// the same database as [`Self::accounts`], whose accounts they refer
    /// to.
    pub fn known_devices(&self) -> PostgresKnownDeviceRepository {
        PostgresKnownDeviceRepository::new(self.pool.clone())
    }

    /// The login attempts of each username (E1-11). They belong to
    /// usernames, not accounts, so they refer to nothing else.
    pub fn login_attempts(&self) -> PostgresLoginAttemptRepository {
        PostgresLoginAttemptRepository::new(self.pool.clone())
    }

    /// The organizations and members of the same database as
    /// [`Self::accounts`]: founding and registering store accounts too.
    pub fn organizations(&self) -> PostgresOrganizationRepository {
        PostgresOrganizationRepository::new(self.pool.clone())
    }

    pub fn password_resets(&self) -> PostgresPasswordResetRepository {
        PostgresPasswordResetRepository::new(self.pool.clone())
    }

    /// The projects and memberships of the same database as
    /// [`Self::organizations`], whose organizations and accounts they refer
    /// to.
    pub fn projects(&self) -> PostgresProjectRepository {
        PostgresProjectRepository::new(self.pool.clone())
    }

    /// What each organization uses Ceiba for and its plugins (E11-4).
    pub fn plugin_choices(&self) -> PostgresPluginChoiceRepository {
        PostgresPluginChoiceRepository::new(self.pool.clone(), self.plugins.clone())
    }

    /// The notifications of the bell (E9-1).
    pub fn notifications(&self) -> PostgresNotificationRepository {
        PostgresNotificationRepository::new(self.pool.clone())
    }

    /// What each person prefers of the emails (E15-3).
    pub fn email_preferences(&self) -> PostgresPreferenceRepository {
        PostgresPreferenceRepository::new(self.pool.clone())
    }

    /// The provider of artificial intelligence of each organization (E14-2).
    pub fn ai_connections(&self) -> PostgresAiConnectionStore {
        PostgresAiConnectionStore::new(self.pool.clone())
    }

    /// The repositories of GitHub and what names each issue (E12-1).
    pub fn github(&self) -> PostgresGitHubStore {
        PostgresGitHubStore::new(self.pool.clone())
    }

    /// The personal tokens (E1-12).
    pub fn access_tokens(&self) -> PostgresAccessTokenRepository {
        PostgresAccessTokenRepository::new(self.pool.clone())
    }

    pub fn sessions(&self) -> PostgresSessionRepository {
        PostgresSessionRepository::new(self.pool.clone())
    }

    /// The versions of each project and their events (E7-1).
    pub fn versions(&self) -> PostgresVersionRepository {
        PostgresVersionRepository::new(self.pool.clone())
    }

    /// What happened in each project (E10-2). It only reads.
    pub fn project_log(&self) -> PostgresProjectLog {
        PostgresProjectLog::new(self.pool.clone())
    }

    /// The saved filters of each project and their events (E8-2).
    pub fn saved_filters(&self) -> PostgresSavedFilterRepository {
        PostgresSavedFilterRepository::new(self.pool.clone())
    }

    /// The sprints of each project and their events (E6-1).
    pub fn sprints(&self) -> PostgresSprintRepository {
        PostgresSprintRepository::new(self.pool.clone())
    }

    /// The issues of each project, their numbers and the decisions about
    /// the statuses being removed (E4-1, D40, D42). They refer to projects,
    /// organizations, statuses and accounts only by their identifiers.
    pub fn issues(&self) -> PostgresIssueRepository {
        PostgresIssueRepository::new(self.pool.clone())
    }

    /// The workflows of each project and their statuses (E5-1). They refer
    /// to projects and organizations only by their identifiers (D37).
    pub fn workflows(&self) -> PostgresWorkflowRepository {
        PostgresWorkflowRepository::new(self.pool.clone())
    }

    /// The same database, read through the pool kept for the questions
    /// about who may write issues (D46): the permission of issues, which
    /// creating and editing also ask while refreshing the copy of the
    /// writers, and the reaction that keeps the copy. Nothing that waits for
    /// the copy may use it, or it would take the connections a refresh
    /// needs.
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

/// Instants are stored in `timestamptz` columns, which hold an absolute
/// instant whatever the time zone of the server or the session.
fn timestamp_to_sql(timestamp: Timestamp) -> OffsetDateTime {
    OffsetDateTime::from(timestamp.as_utc_date_time())
}

/// The key of a transaction-scoped advisory lock, in the one-key space, of
/// `key` in the table `table`: a 64-bit FNV-1a hash of `table:key`.
///
/// Written here rather than taken from `std`, whose hasher may change
/// between versions of Rust and is seeded per process: two servers on the
/// same database must compute the same key. Two keys that collide only wait
/// for each other. Every transaction of this crate takes at most one of
/// these locks, as its first statement, so a collision never deadlocks;
/// attaching a file also takes, last, one of another kind (D82).
fn advisory_lock_key(table: &str, key: &str) -> i64 {
    let bytes = table.as_bytes().iter().chain(b":").chain(key.as_bytes());
    // The same 64 bits, read as the signed integer PostgreSQL takes.
    i64::from_be_bytes(fnv1a(bytes).to_be_bytes())
}

/// The 64-bit FNV-1a hash of `bytes`.
fn fnv1a<'a>(bytes: impl Iterator<Item = &'a u8>) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.fold(OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

fn timestamp_from_sql(instant: OffsetDateTime) -> Result<Timestamp, StorageError> {
    let millis = instant.unix_timestamp_nanos().div_euclid(1_000_000);
    let millis = i64::try_from(millis).map_err(storage_error)?;
    Timestamp::from_unix_millis(millis)
        .map_err(|_| storage_error(format!("stored instant {instant} is out of range")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crc_is_the_one_of_sqlx() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(
            migrate_lock_id("ceiba"),
            0x3d32_ad9e * i64::from(crc32(b"ceiba"))
        );
    }

    #[test]
    fn the_hash_is_fnv1a() {
        // Test vectors of the FNV-1a specification.
        assert_eq!(fnv1a(b"".iter()), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a".iter()), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn the_key_is_the_hash_of_the_table_and_the_key() {
        let expected = fnv1a(b"known_device:abc".iter());
        assert_eq!(
            advisory_lock_key("known_device", "abc"),
            i64::from_be_bytes(expected.to_be_bytes())
        );
        assert_ne!(
            advisory_lock_key("known_device", "abc"),
            advisory_lock_key("login_attempt", "abc")
        );
    }
}
