use ceiba_plugins::application::ports::{PluginChoiceRepository, SaveOutcome, StorageError};
use ceiba_plugins::domain::{OrganizationId, PluginChoice, PluginsChosen};
use sqlx::{PgPool, Row};

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::plugin_storage_error;
use crate::event_row::plugins_event_row;
use crate::plugin_row::choice_from_columns;

/// What each organization chose, in the `plugin_choice` and `chosen_plugin`
/// tables of a PostgreSQL database, and its events in `change_event` (E11-4).
#[derive(Debug, Clone)]
pub struct PostgresPluginChoiceRepository {
    pool: PgPool,
}

impl PostgresPluginChoiceRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl PluginChoiceRepository for PostgresPluginChoiceRepository {
    async fn find(
        &self,
        organization: OrganizationId,
    ) -> Result<Option<PluginChoice>, StorageError> {
        // One statement, so the choice and its plugins are of one revision.
        let rows = sqlx::query(
            "SELECT c.workspace_use, c.revision, c.updated_at, p.plugin
             FROM plugin_choice c
             LEFT JOIN chosen_plugin p ON p.organization_id = c.organization_id
             WHERE c.organization_id = $1::uuid",
        )
        .bind(organization.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(plugin_storage_error)?;
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        let plugins = rows
            .iter()
            .filter_map(|row| row.try_get("plugin").transpose())
            .collect::<Result<Vec<String>, _>>()
            .map_err(plugin_storage_error)?;
        let workspace_use: String = first
            .try_get("workspace_use")
            .map_err(plugin_storage_error)?;
        let updated_at = first.try_get("updated_at").map_err(plugin_storage_error)?;
        choice_from_columns(
            organization,
            &workspace_use,
            &plugins,
            first.try_get("revision").map_err(plugin_storage_error)?,
            timestamp_from_sql(updated_at).map_err(|error| plugin_storage_error(error.message))?,
        )
        .map(Some)
    }

    async fn save(
        &self,
        choice: &PluginChoice,
        event: &PluginsChosen,
    ) -> Result<SaveOutcome, StorageError> {
        let organization = choice.organization_id().as_id().to_string();
        let workspace_use = choice.selection().workspace_use().id();
        let updated_at = timestamp_to_sql(choice.updated_at());
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(plugin_storage_error)?;
        // The primary key and the revision in the condition make checking
        // and saving one atomic operation: of two saves of one revision,
        // only the first finds what it expects.
        let query = if choice.revision() == 1 {
            sqlx::query(
                "INSERT INTO plugin_choice
                     (workspace_use, revision, updated_at, organization_id, created_at)
                 VALUES ($1, $2, $3, $4::uuid, $3)
                 ON CONFLICT (organization_id) DO NOTHING",
            )
        } else {
            sqlx::query(
                "UPDATE plugin_choice
                 SET workspace_use = $1, revision = $2, updated_at = $3
                 WHERE organization_id = $4::uuid AND revision = $2 - 1",
            )
        };
        let saved = query
            .bind(workspace_use)
            .bind(i64::from(choice.revision()))
            .bind(updated_at)
            .bind(&organization)
            .execute(&mut *transaction)
            .await
            .map_err(plugin_storage_error)?;
        if saved.rows_affected() == 0 {
            return Ok(SaveOutcome::Stale);
        }
        sqlx::query("DELETE FROM chosen_plugin WHERE organization_id = $1::uuid")
            .bind(&organization)
            .execute(&mut *transaction)
            .await
            .map_err(plugin_storage_error)?;
        for plugin in choice.selection().plugins() {
            sqlx::query(
                "INSERT INTO chosen_plugin (organization_id, plugin) VALUES ($1::uuid, $2)",
            )
            .bind(&organization)
            .bind(plugin.id())
            .execute(&mut *transaction)
            .await
            .map_err(plugin_storage_error)?;
        }
        insert_event_row(&mut transaction, plugins_event_row(event))
            .await
            .map_err(plugin_storage_error)?;
        transaction.commit().await.map_err(plugin_storage_error)?;
        Ok(SaveOutcome::Saved)
    }
}
