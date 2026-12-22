use ceiba_identity::application::ports::{SaveSessionOutcome, SessionRepository, StorageError};
use ceiba_identity::domain::{AccountId, IdentityEvent, Session, SessionId, SessionTokenHash};
use ceiba_kernel::Timestamp;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;

use super::account::insert_events;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::storage_error;
use crate::known_device_row::cutoff;
use crate::session_row::session_from_columns;

const COLUMNS: &str = "id::text AS id, account_id::text AS account_id, token_hash, device,
     credential_version, expires_at, revoked_at, created_at, updated_at";

/// Sessions in the `session` table of a PostgreSQL database, and their
/// events in `change_event`.
#[derive(Debug, Clone)]
pub struct PostgresSessionRepository {
    pool: PgPool,
}

impl PostgresSessionRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// `condition` is one of the fixed conditions below, never outside text.
    async fn find_where(
        &self,
        condition: &str,
        value: String,
    ) -> Result<Vec<Session>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM session WHERE {condition}"
        )))
        .bind(value)
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(session_from_row).collect()
    }
}

impl SessionRepository for PostgresSessionRepository {
    async fn find_by_id(&self, id: SessionId) -> Result<Option<Session>, StorageError> {
        let found = self
            .find_where("id = $1::uuid", id.as_id().to_string())
            .await?;
        Ok(found.into_iter().next())
    }

    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<Session>, StorageError> {
        let found = self
            .find_where("token_hash = $1", token_hash.as_str().to_owned())
            .await?;
        Ok(found.into_iter().next())
    }

    async fn list_by_account(&self, account_id: AccountId) -> Result<Vec<Session>, StorageError> {
        self.find_where("account_id = $1::uuid", account_id.as_id().to_string())
            .await
    }

    async fn save(
        &self,
        session: &Session,
        events: &[IdentityEvent],
    ) -> Result<SaveSessionOutcome, StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;

        // A conflict on the identifier is an update of that session: only
        // its end, its revocation and its credential version ever change. The credential
        // version never goes back, so a copy read before a password change
        // does not undo it. Revocation is final: once revoked, the row is
        // not updated again.
        let result = sqlx::query(
            "INSERT INTO session
                 (id, account_id, token_hash, device, credential_version, expires_at,
                  revoked_at, created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (id) DO UPDATE SET
                 credential_version =
                     GREATEST(session.credential_version, excluded.credential_version),
                 expires_at = excluded.expires_at,
                 revoked_at = excluded.revoked_at,
                 updated_at = excluded.updated_at
             WHERE session.revoked_at IS NULL",
        )
        .bind(session.id().as_id().to_string())
        .bind(session.account_id().as_id().to_string())
        .bind(session.token_hash().as_str())
        .bind(session.device().map(|device| device.as_str()))
        .bind(i64::from(session.credential_version()))
        .bind(timestamp_to_sql(session.expires_at()))
        .bind(session.revoked_at().map(timestamp_to_sql))
        .bind(timestamp_to_sql(session.started_at()))
        .bind(timestamp_to_sql(session.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;

        // An older copy of a revoked session: nothing to store, not even its
        // events. Dropping the transaction rolls it back.
        if result.rows_affected() == 0 {
            return Ok(SaveSessionOutcome::AlreadyRevoked);
        }

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveSessionOutcome::Saved)
    }

    async fn forget_ended(&self, now: Timestamp) -> Result<(), StorageError> {
        let Some(cutoff) = cutoff(now, Session::KEPT_AFTER_END) else {
            return Ok(());
        };
        // `Session::is_forgettable`, row by row. The rows are locked in the
        // order of their identifiers, so two servers cleaning at the same
        // time never wait for each other in a circle.
        sqlx::query(
            "WITH ended AS (
                 SELECT id FROM session
                 WHERE COALESCE(revoked_at, expires_at) <= $1
                 ORDER BY id
                 FOR UPDATE
             )
             DELETE FROM session WHERE id IN (SELECT id FROM ended)",
        )
        .bind(timestamp_to_sql(cutoff))
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(())
    }
}

fn session_from_row(row: &PgRow) -> Result<Session, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let instant = |column: &str| {
        row.try_get::<OffsetDateTime, _>(column)
            .map_err(storage_error)
            .and_then(timestamp_from_sql)
    };
    let revoked_at = row
        .try_get::<Option<OffsetDateTime>, _>("revoked_at")
        .map_err(storage_error)?
        .map(timestamp_from_sql)
        .transpose()?;
    let device = row
        .try_get::<Option<String>, _>("device")
        .map_err(storage_error)?;
    session_from_columns(
        &text("id")?,
        &text("account_id")?,
        text("token_hash")?,
        device,
        row.try_get("credential_version").map_err(storage_error)?,
        instant("expires_at")?,
        revoked_at,
        instant("created_at")?,
        instant("updated_at")?,
    )
}
