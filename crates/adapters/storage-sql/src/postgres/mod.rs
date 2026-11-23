//! PostgreSQL: the storage of the server, self-hosted or in the cloud.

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

use ceiba_identity::application::ports::StorageError;
use ceiba_kernel::Timestamp;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row as _};
use time::OffsetDateTime;

pub use account::PostgresAccountRepository;
pub use event_inbox::PostgresEventInbox;
pub use issue::PostgresIssueRepository;
pub use known_device::PostgresKnownDeviceRepository;
pub use login_attempt::PostgresLoginAttemptRepository;
pub use organization::PostgresOrganizationRepository;
pub use password_reset::PostgresPasswordResetRepository;
pub use project::PostgresProjectRepository;
pub use session::PostgresSessionRepository;
pub use workflow::PostgresWorkflowRepository;

use crate::error::storage_error;
use crate::rollback::{self, UndoMigrationError};

/// Versioned migrations of the PostgreSQL dialect, embedded in the binary.
static MIGRATOR: Migrator = sqlx::migrate!("migrations/postgres");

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
}

impl PostgresStorage {
    /// Connects to the database of a `postgres://` URL and applies the
    /// pending migrations. It refuses a database whose schema is newer than
    /// the one this version knows.
    pub async fn connect(url: &str) -> Result<Self, StorageError> {
        let pool = PgPoolOptions::new()
            .connect(url)
            .await
            .map_err(storage_error)?;
        MIGRATOR.run(&pool).await.map_err(storage_error)?;
        Ok(Self { pool })
    }

    /// Connects to the database of a `postgres://` URL, without migrating
    /// it, and undoes migration `version` (see [`undo`]): the way back to
    /// the release before it without restoring a copy. Every instance of
    /// the server must be stopped first.
    pub async fn undo_migration(url: &str, version: i64) -> Result<(), UndoMigrationError> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(url)
            .await
            .map_err(|error| UndoMigrationError::Storage(storage_error(error)))?;
        let undone = undo(&pool, version).await;
        pool.close().await;
        undone
    }

    pub fn accounts(&self) -> PostgresAccountRepository {
        PostgresAccountRepository::new(self.pool.clone())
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

    pub fn sessions(&self) -> PostgresSessionRepository {
        PostgresSessionRepository::new(self.pool.clone())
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

    /// Closes every connection. Dropping the storage closes them too, but in
    /// the background; this waits until it is done.
    pub async fn close(self) {
        self.pool.close().await;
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
/// for each other. Every transaction of this crate takes at most one
/// advisory lock, as its first statement, so a collision never deadlocks.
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
