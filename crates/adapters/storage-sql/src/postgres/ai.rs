use ceiba_ai::application::ports::{ConnectionStore, StorageError};
use ceiba_ai::domain::{AiConnected, AiDisconnected, Connection, OrganizationId};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::ai_row::connection_from_columns;
use crate::error::ai_storage_error;
use crate::event_row::{ai_connected_event_row, ai_disconnected_event_row};

/// The key, the provider, the model, who connected it and when.
type StoredConnection = (String, String, String, String, OffsetDateTime);

/// The provider of artificial intelligence of each organization, in the
/// `ai_connection` table of a PostgreSQL database, and its events in
/// `change_event` (E14-2).
#[derive(Debug, Clone)]
pub struct PostgresAiConnectionStore {
    pool: PgPool,
}

impl PostgresAiConnectionStore {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl ConnectionStore for PostgresAiConnectionStore {
    async fn find(&self, organization: OrganizationId) -> Result<Option<Connection>, StorageError> {
        let stored: Option<StoredConnection> = sqlx::query_as(
            "SELECT api_key, provider, model, connected_by::text, connected_at FROM ai_connection
             WHERE organization_id = $1::uuid",
        )
        .bind(organization.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(ai_storage_error)?;
        let Some((key, provider, model, connected_by, connected_at)) = stored else {
            return Ok(None);
        };
        let connected_at =
            timestamp_from_sql(connected_at).map_err(|error| ai_storage_error(error.message))?;
        connection_from_columns(
            organization,
            key,
            (&provider, &model),
            &connected_by,
            connected_at,
        )
        .map(Some)
    }

    async fn connect(&self, event: &AiConnected, keeps_key: bool) -> Result<bool, StorageError> {
        let new = &event.connection;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(ai_storage_error)?;
        // Each one is a single sentence, so two at once do not mix.
        let statement = if keeps_key {
            "UPDATE ai_connection SET model = $3, connected_by = $4::uuid, connected_at = $5
             WHERE organization_id = $1::uuid AND api_key = $2 AND provider = $6"
        } else {
            "INSERT INTO ai_connection (organization_id, api_key, model, connected_by, connected_at,
                                        provider)
             VALUES ($1::uuid, $2, $3, $4::uuid, $5, $6)
             ON CONFLICT (organization_id) DO UPDATE
             SET api_key = excluded.api_key, provider = excluded.provider,
                 model = excluded.model,
                 connected_by = excluded.connected_by, connected_at = excluded.connected_at"
        };
        let stored = sqlx::query(statement)
            .bind(new.organization_id.as_id().to_string())
            .bind(new.key.as_str())
            .bind(new.model.tier.id())
            .bind(new.connected_by.as_id().to_string())
            .bind(timestamp_to_sql(new.connected_at))
            .bind(new.model.provider.id())
            .execute(&mut *transaction)
            .await
            .map_err(ai_storage_error)?;
        if stored.rows_affected() == 0 {
            return Ok(false);
        }
        insert_event_row(&mut transaction, ai_connected_event_row(event))
            .await
            .map_err(ai_storage_error)?;
        transaction.commit().await.map_err(ai_storage_error)?;
        Ok(true)
    }

    async fn disconnect(&self, event: &AiDisconnected) -> Result<bool, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(ai_storage_error)?;
        let deleted = sqlx::query("DELETE FROM ai_connection WHERE organization_id = $1::uuid")
            .bind(event.organization_id.as_id().to_string())
            .execute(&mut *transaction)
            .await
            .map_err(ai_storage_error)?;
        if deleted.rows_affected() == 0 {
            return Ok(false);
        }
        insert_event_row(&mut transaction, ai_disconnected_event_row(event))
            .await
            .map_err(ai_storage_error)?;
        transaction.commit().await.map_err(ai_storage_error)?;
        Ok(true)
    }
}
