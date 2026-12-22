use ceiba_identity::application::ports::{
    PasswordResetRepository, SaveIssuedResetOutcome, StorageError,
};
use ceiba_identity::domain::{IdentityEvent, OrganizationMember, PasswordReset, SessionTokenHash};
use ceiba_kernel::Timestamp;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;

use super::account::insert_events;
use super::organization::actor_unchanged;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::storage_error;
use crate::known_device_row::cutoff;
use crate::password_reset_row::password_reset_from_columns;

/// Codes to reset a password in the `password_reset` table of a PostgreSQL
/// database, and their events in `change_event`.
#[derive(Debug, Clone)]
pub struct PostgresPasswordResetRepository {
    pool: PgPool,
}

impl PostgresPasswordResetRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl PasswordResetRepository for PostgresPasswordResetRepository {
    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<PasswordReset>, StorageError> {
        let row = sqlx::query(
            "SELECT id::text AS id, account_id::text AS account_id, token_hash,
                    issued_by::text AS issued_by, credential_version, expires_at, used_at,
                    created_at, updated_at
             FROM password_reset
             WHERE token_hash = $1",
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

        // The issuer's membership and account stay locked for share until
        // the end, in the lock order of `actor_unchanged`: an expulsion or
        // a deactivation waits for the code to be stored, and one that
        // committed first fails the check.
        if !actor_unchanged(&mut transaction, actor).await? {
            return Ok(SaveIssuedResetOutcome::Stale);
        }
        // A new code: a repeated identifier or token hash breaks a unique
        // constraint and is an error.
        sqlx::query(
            "INSERT INTO password_reset
                 (id, account_id, token_hash, issued_by, credential_version, expires_at,
                  used_at, created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3, $4::uuid, $5, $6, $7, $8, $9)",
        )
        .bind(reset.id().as_id().to_string())
        .bind(reset.account_id().as_id().to_string())
        .bind(reset.token_hash().as_str())
        .bind(reset.issued_by().as_id().to_string())
        .bind(i64::from(reset.credential_version()))
        .bind(timestamp_to_sql(reset.expires_at()))
        .bind(reset.used_at().map(timestamp_to_sql))
        .bind(timestamp_to_sql(reset.issued_at()))
        .bind(timestamp_to_sql(reset.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;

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
             VALUES ($1::uuid, $2::uuid, $3, $4::uuid, $5, $6, $7, $8, $9)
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
        .bind(timestamp_to_sql(reset.expires_at()))
        .bind(reset.used_at().map(timestamp_to_sql))
        .bind(timestamp_to_sql(reset.issued_at()))
        .bind(timestamp_to_sql(reset.updated_at()))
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
        // `PasswordReset::is_forgettable`, row by row. The rows are locked in the
        // order of their identifiers, so two servers cleaning at the same
        // time never wait for each other in a circle.
        sqlx::query(
            "WITH ended AS (
                 SELECT id FROM password_reset
                 WHERE COALESCE(used_at, expires_at) <= $1
                 ORDER BY id
                 FOR UPDATE
             )
             DELETE FROM password_reset WHERE id IN (SELECT id FROM ended)",
        )
        .bind(timestamp_to_sql(cutoff))
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(())
    }
}

fn password_reset_from_row(row: &PgRow) -> Result<PasswordReset, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let instant = |column: &str| {
        row.try_get::<OffsetDateTime, _>(column)
            .map_err(storage_error)
            .and_then(timestamp_from_sql)
    };
    let used_at = row
        .try_get::<Option<OffsetDateTime>, _>("used_at")
        .map_err(storage_error)?
        .map(timestamp_from_sql)
        .transpose()?;
    password_reset_from_columns(
        &text("id")?,
        &text("account_id")?,
        text("token_hash")?,
        &text("issued_by")?,
        row.try_get("credential_version").map_err(storage_error)?,
        instant("expires_at")?,
        used_at,
        instant("created_at")?,
        instant("updated_at")?,
    )
}
