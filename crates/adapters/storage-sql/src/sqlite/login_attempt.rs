use ceiba_identity::application::ports::{LoginAttemptRepository, StorageError};
use ceiba_identity::domain::{AttemptDecision, LoginAttempts, LoginThrottlePolicy, Username};
use ceiba_kernel::Timestamp;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use super::{timestamp_from_text, timestamp_to_text};
use crate::error::storage_error;
use crate::login_attempt_row::{failures_to_column, forget_cutoff, login_attempts_from_columns};

/// The login attempts of each username in the `login_attempt` table of a
/// SQLite database (E1-11).
///
/// SQLite lets one writer in at a time. Every operation that changes rows
/// holds that single write lock from its first read to its commit, so the
/// operations happen one after the other, whole.
#[derive(Debug, Clone)]
pub struct SqliteLoginAttemptRepository {
    pool: SqlitePool,
}

impl SqliteLoginAttemptRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl LoginAttemptRepository for SqliteLoginAttemptRepository {
    async fn register_attempt(
        &self,
        username: &Username,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<AttemptDecision, StorageError> {
        // `BEGIN IMMEDIATE` takes the write lock before anything is read,
        // waiting for it as long as the busy timeout allows. A plain
        // deferred transaction would read first, and two of them could start
        // from the same record (or from none, the first attempts on a
        // username) before either writes. The lock does not depend on a row
        // existing, unlike a no-op `UPDATE` of the row. Leaving this function
        // before `commit` rolls everything back.
        let mut transaction = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage_error)?;

        let row = sqlx::query(
            "SELECT username, failures, last_attempt_at, locked_until
             FROM login_attempt
             WHERE username = ?1",
        )
        .bind(username.as_str())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(storage_error)?;
        let previous = row.as_ref().map(login_attempts_from_row).transpose()?;

        // The rule is the domain's; this only stores what it answers.
        let (decision, record) = LoginAttempts::register(previous.as_ref(), username, now, policy);
        if let Some(record) = record {
            sqlx::query(
                "INSERT INTO login_attempt
                     (username, failures, last_attempt_at, locked_until, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)
                 ON CONFLICT (username) DO UPDATE SET
                     failures = excluded.failures,
                     last_attempt_at = excluded.last_attempt_at,
                     locked_until = excluded.locked_until,
                     updated_at = excluded.updated_at",
            )
            .bind(record.username().as_str())
            .bind(failures_to_column(record.failures()))
            .bind(timestamp_to_text(record.last_attempt_at()))
            .bind(record.locked_until().map(timestamp_to_text))
            .bind(timestamp_to_text(now))
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        }

        transaction.commit().await.map_err(storage_error)?;
        Ok(decision)
    }

    async fn clear(&self, username: &Username) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM login_attempt WHERE username = ?1")
            .bind(username.as_str())
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn forget_idle(
        &self,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<(), StorageError> {
        let Some(cutoff) = forget_cutoff(now, policy) else {
            return Ok(());
        };
        // `LoginAttempts::is_idle`, row by row: not locked at `now` and the
        // last attempt `forget_after` ago or more (see `forget_cutoff`).
        // Instants are text of fixed width, so they compare as text. One
        // statement takes the single write lock, so a `register_attempt`
        // runs wholly before or wholly after it.
        sqlx::query(
            "DELETE FROM login_attempt
             WHERE (locked_until IS NULL OR locked_until <= ?1)
               AND last_attempt_at <= ?2",
        )
        .bind(timestamp_to_text(now))
        .bind(timestamp_to_text(cutoff))
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(())
    }

    async fn find(&self, username: &Username) -> Result<Option<LoginAttempts>, StorageError> {
        let row = sqlx::query(
            "SELECT username, failures, last_attempt_at, locked_until
             FROM login_attempt
             WHERE username = ?1",
        )
        .bind(username.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(login_attempts_from_row).transpose()
    }
}

fn login_attempts_from_row(row: &SqliteRow) -> Result<LoginAttempts, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let locked_until = row
        .try_get::<Option<String>, _>("locked_until")
        .map_err(storage_error)?
        .as_deref()
        .map(timestamp_from_text)
        .transpose()?;
    login_attempts_from_columns(
        &text("username")?,
        row.try_get("failures").map_err(storage_error)?,
        timestamp_from_text(&text("last_attempt_at")?)?,
        locked_until,
    )
}
