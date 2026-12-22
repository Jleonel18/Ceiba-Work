use ceiba_identity::application::ports::{SaveSessionOutcome, SessionRepository, StorageError};
use ceiba_identity::domain::{AccountId, IdentityEvent, Session, SessionId, SessionTokenHash};
use ceiba_kernel::Timestamp;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use super::account::insert_events;
use super::{timestamp_from_text, timestamp_to_text};
use crate::error::storage_error;
use crate::known_device_row::cutoff;
use crate::session_row::session_from_columns;

const COLUMNS: &str =
    "id, account_id, token_hash, device, credential_version, expires_at, revoked_at,
     created_at, updated_at";

/// Sessions in the `session` table of a SQLite database, and their events in
/// `change_event`.
#[derive(Debug, Clone)]
pub struct SqliteSessionRepository {
    pool: SqlitePool,
}

impl SqliteSessionRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    async fn find_where(
        &self,
        condition: &str,
        value: String,
    ) -> Result<Vec<Session>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM session WHERE {condition} = ?1"
        )))
        .bind(value)
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(session_from_row).collect()
    }
}

impl SessionRepository for SqliteSessionRepository {
    async fn find_by_id(&self, id: SessionId) -> Result<Option<Session>, StorageError> {
        let found = self.find_where("id", id.as_id().to_string()).await?;
        Ok(found.into_iter().next())
    }

    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<Session>, StorageError> {
        let found = self
            .find_where("token_hash", token_hash.as_str().to_owned())
            .await?;
        Ok(found.into_iter().next())
    }

    async fn list_by_account(&self, account_id: AccountId) -> Result<Vec<Session>, StorageError> {
        self.find_where("account_id", account_id.as_id().to_string())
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
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET
                 credential_version =
                     MAX(session.credential_version, excluded.credential_version),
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
        .bind(timestamp_to_text(session.expires_at()))
        .bind(session.revoked_at().map(timestamp_to_text))
        .bind(timestamp_to_text(session.started_at()))
        .bind(timestamp_to_text(session.updated_at()))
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
        // `Session::is_forgettable`, row by row. Instants are text of fixed
        // width, so they compare as text.
        sqlx::query("DELETE FROM session WHERE COALESCE(revoked_at, expires_at) <= ?1")
            .bind(timestamp_to_text(cutoff))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }
}

fn session_from_row(row: &SqliteRow) -> Result<Session, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let optional = |column: &str| {
        row.try_get::<Option<String>, _>(column)
            .map_err(storage_error)
    };
    let revoked_at = optional("revoked_at")?
        .as_deref()
        .map(timestamp_from_text)
        .transpose()?;
    session_from_columns(
        &text("id")?,
        &text("account_id")?,
        text("token_hash")?,
        optional("device")?,
        row.try_get("credential_version").map_err(storage_error)?,
        timestamp_from_text(&text("expires_at")?)?,
        revoked_at,
        timestamp_from_text(&text("created_at")?)?,
        timestamp_from_text(&text("updated_at")?)?,
    )
}
