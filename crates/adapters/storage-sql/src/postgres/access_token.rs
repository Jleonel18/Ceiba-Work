use ceiba_identity::application::ports::{AccessTokenRepository, StorageError};
use ceiba_identity::domain::{
    AccessToken, AccessTokenId, AccountId, IdentityEvent, OrganizationId, SessionTokenHash,
};
use ceiba_kernel::Timestamp;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;

use super::account::insert_events;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::access_token_row::AccessTokenColumns;
use crate::error::storage_error;
use crate::known_device_row::cutoff;

const SELECT: &str = "SELECT id::text AS id, account_id::text AS account_id,
     organization_id::text AS organization_id, name, access, token_hash,
     credential_version, created_at, expires_at, revoked_at FROM access_token";

/// Personal tokens in the `access_token` table of a PostgreSQL database, and
/// their events in `change_event` (E1-12).
#[derive(Debug, Clone)]
pub struct PostgresAccessTokenRepository {
    pool: PgPool,
}

impl PostgresAccessTokenRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl AccessTokenRepository for PostgresAccessTokenRepository {
    async fn find_by_id(&self, id: AccessTokenId) -> Result<Option<AccessToken>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("{SELECT} WHERE id = $1::uuid")))
            .bind(id.as_id().to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        row.as_ref().map(token_from_row).transpose()
    }

    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<AccessToken>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "{SELECT} WHERE token_hash = $1"
        )))
        .bind(token_hash.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(token_from_row).transpose()
    }

    async fn list(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<Vec<AccessToken>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "{SELECT} WHERE account_id = $1::uuid AND organization_id = $2::uuid"
        )))
        .bind(account.as_id().to_string())
        .bind(organization.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(token_from_row).collect()
    }

    async fn add(&self, token: &AccessToken, event: &IdentityEvent) -> Result<(), StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        sqlx::query(
            "INSERT INTO access_token
                 (id, account_id, organization_id, name, access, token_hash,
                  credential_version, created_at, expires_at, revoked_at)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(token.id().as_id().to_string())
        .bind(token.account_id().as_id().to_string())
        .bind(token.organization_id().as_id().to_string())
        .bind(token.name().as_str())
        .bind(token.access().id())
        .bind(token.token_hash().as_str())
        .bind(i64::from(token.credential_version()))
        .bind(timestamp_to_sql(token.created_at()))
        .bind(timestamp_to_sql(token.expires_at()))
        .bind(token.revoked_at().map(timestamp_to_sql))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        insert_events(&mut transaction, std::slice::from_ref(event)).await?;
        transaction.commit().await.map_err(storage_error)
    }

    async fn revoke(
        &self,
        token: &AccessToken,
        event: &IdentityEvent,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The condition makes checking and revoking one operation: of two at
        // the same time, only one finds the token still working.
        let revoked = sqlx::query(
            "UPDATE access_token SET revoked_at = $1 WHERE id = $2::uuid AND revoked_at IS NULL",
        )
        .bind(token.revoked_at().map(timestamp_to_sql))
        .bind(token.id().as_id().to_string())
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if revoked.rows_affected() == 0 {
            return Ok(false);
        }
        insert_events(&mut transaction, std::slice::from_ref(event)).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(true)
    }

    async fn forget_ended(&self, now: Timestamp) -> Result<(), StorageError> {
        let Some(cutoff) = cutoff(now, AccessToken::KEPT_AFTER_END) else {
            return Ok(());
        };
        // `AccessToken::is_forgettable`, row by row. The rows are locked in the
        // order of their identifiers, so two servers cleaning at the same
        // time never wait for each other in a circle.
        sqlx::query(
            "WITH ended AS (
                 SELECT id FROM access_token
                 WHERE COALESCE(revoked_at, expires_at) <= $1
                 ORDER BY id
                 FOR UPDATE
             )
             DELETE FROM access_token WHERE id IN (SELECT id FROM ended)",
        )
        .bind(timestamp_to_sql(cutoff))
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(())
    }
}

fn token_from_row(row: &PgRow) -> Result<AccessToken, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let instant = |column: &str| {
        row.try_get::<OffsetDateTime, _>(column)
            .map_err(storage_error)
            .and_then(timestamp_from_sql)
    };
    let revoked_at: Option<OffsetDateTime> = row.try_get("revoked_at").map_err(storage_error)?;
    AccessTokenColumns {
        id: text("id")?,
        account_id: text("account_id")?,
        organization_id: text("organization_id")?,
        name: text("name")?,
        access: text("access")?,
        token_hash: text("token_hash")?,
        credential_version: row.try_get("credential_version").map_err(storage_error)?,
        created_at: instant("created_at")?,
        expires_at: instant("expires_at")?,
        revoked_at: revoked_at.map(timestamp_from_sql).transpose()?,
    }
    .try_into()
}
