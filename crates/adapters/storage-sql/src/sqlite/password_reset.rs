use ceiba_identity::application::ports::{
    PasswordResetRepository, SaveIssuedResetOutcome, StorageError,
};
use ceiba_identity::domain::{IdentityEvent, OrganizationMember, PasswordReset, SessionTokenHash};
use ceiba_kernel::Timestamp;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use super::account::insert_events;
use super::{timestamp_from_text, timestamp_to_text};
use crate::error::storage_error;
use crate::known_device_row::cutoff;
use crate::password_reset_row::password_reset_from_columns;

/// Codes to reset a password in the `password_reset` table of a SQLite
/// database, and their events in `change_event`.
#[derive(Debug, Clone)]
pub struct SqlitePasswordResetRepository {
    pool: SqlitePool,
}

impl SqlitePasswordResetRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl PasswordResetRepository for SqlitePasswordResetRepository {
    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<PasswordReset>, StorageError> {
        let row = sqlx::query(
            "SELECT id, account_id, token_hash, issued_by, credential_version, expires_at,
                    used_at, created_at, updated_at
             FROM password_reset
             WHERE token_hash = ?1",
        )
        .bind(token_hash.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(password_reset_from_row).transpose()
    }

    async fn save_issued(
        &self,
        reset: &PasswordReset,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<SaveIssuedResetOutcome, StorageError> {
        if actor.account_id() != reset.issued_by() {
            return Err(storage_error("the actor is not who issued the code"));
        }
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;

        // One statement, so check and save are atomic: the code is only
        // stored while the issuer's membership is the one it was authorized
        // with and its account is active. A repeated identifier or token
        // hash breaks a unique constraint and is an error.
        let result = sqlx::query(
            "INSERT INTO password_reset
                 (id, account_id, token_hash, issued_by, credential_version, expires_at,
                  used_at, created_at, updated_at)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
             WHERE EXISTS (
                 SELECT 1 FROM organization_member
                 JOIN account ON account.id = organization_member.account_id
                 WHERE organization_member.organization_id = ?10
                   AND organization_member.account_id = ?4
                   AND organization_member.revision = ?11
                   AND organization_member.expelled_at IS NULL
                   AND organization_member.left_at IS NULL
                   AND account.active = 1
             )",
        )
        .bind(reset.id().as_id().to_string())
        .bind(reset.account_id().as_id().to_string())
        .bind(reset.token_hash().as_str())
        .bind(reset.issued_by().as_id().to_string())
        .bind(i64::from(reset.credential_version()))
        .bind(timestamp_to_text(reset.expires_at()))
        .bind(reset.used_at().map(timestamp_to_text))
        .bind(timestamp_to_text(reset.issued_at()))
        .bind(timestamp_to_text(reset.updated_at()))
        .bind(actor.organization_id().as_id().to_string())
        .bind(i64::from(actor.revision()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if result.rows_affected() == 0 {
            return Ok(SaveIssuedResetOutcome::Stale);
        }

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveIssuedResetOutcome::Saved)
    }

    async fn save(
        &self,
        reset: &PasswordReset,
        events: &[IdentityEvent],
    ) -> Result<(), StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;

        // A conflict on the identifier is an update of that code: only its
        // use ever changes, and once used the row is not updated again.
        let result = sqlx::query(
            "INSERT INTO password_reset
                 (id, account_id, token_hash, issued_by, credential_version, expires_at,
                  used_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET
                 used_at = excluded.used_at,
                 updated_at = excluded.updated_at
             WHERE password_reset.used_at IS NULL",
        )
        .bind(reset.id().as_id().to_string())
        .bind(reset.account_id().as_id().to_string())
        .bind(reset.token_hash().as_str())
        .bind(reset.issued_by().as_id().to_string())
        .bind(i64::from(reset.credential_version()))
        .bind(timestamp_to_text(reset.expires_at()))
        .bind(reset.used_at().map(timestamp_to_text))
        .bind(timestamp_to_text(reset.issued_at()))
        .bind(timestamp_to_text(reset.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;

        // An older copy of a used code: nothing to store, not even its
        // events. Dropping the transaction rolls it back.
        if result.rows_affected() == 0 {
            return Ok(());
        }

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)
    }

    async fn forget_ended(&self, now: Timestamp) -> Result<(), StorageError> {
        let Some(cutoff) = cutoff(now, PasswordReset::KEPT_AFTER_END) else {
            return Ok(());
        };
        // `PasswordReset::is_forgettable`, row by row. Instants are text of fixed
        // width, so they compare as text.
        sqlx::query("DELETE FROM password_reset WHERE COALESCE(used_at, expires_at) <= ?1")
            .bind(timestamp_to_text(cutoff))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }
}

fn password_reset_from_row(row: &SqliteRow) -> Result<PasswordReset, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let used_at = row
        .try_get::<Option<String>, _>("used_at")
        .map_err(storage_error)?
        .as_deref()
        .map(timestamp_from_text)
        .transpose()?;
    password_reset_from_columns(
        &text("id")?,
        &text("account_id")?,
        text("token_hash")?,
        &text("issued_by")?,
        row.try_get("credential_version").map_err(storage_error)?,
        timestamp_from_text(&text("expires_at")?)?,
        used_at,
        timestamp_from_text(&text("created_at")?)?,
        timestamp_from_text(&text("updated_at")?)?,
    )
}
