use ceiba_plugins::application::ports::{
    EraseOutcome, PluginChoiceRepository, SaveOutcome, StorageError, TurnOutcome,
};
use ceiba_plugins::domain::{
    InstalledPlugins, OrganizationId, Plugin, PluginChoice, PluginDataErased, PluginsChosen,
    ProjectId, ProjectPluginTurned,
};
use sqlx::{PgPool, Row};

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::plugin_storage_error;
use crate::event_row::{plugin_data_event_row, plugins_event_row, project_plugin_event_row};
use crate::plugin_row::{choice_from_columns, plugins_of};

/// The plugins that have something stored for an organization: the same
/// tables as in [`erasure`].
const WITH_DATA: &str = "SELECT 'notifications' WHERE EXISTS
         (SELECT 1 FROM notification WHERE organization_id = $1::uuid)
     UNION ALL SELECT 'email' WHERE EXISTS
         (SELECT 1 FROM email_preference WHERE organization_id = $1::uuid)
     UNION ALL SELECT 'github' WHERE EXISTS
         (SELECT 1 FROM github_repository WHERE organization_id = $1::uuid)
     UNION ALL SELECT 'mcp' WHERE EXISTS
         (SELECT 1 FROM access_token WHERE organization_id = $1::uuid)
     UNION ALL SELECT 'ai' WHERE EXISTS
         (SELECT 1 FROM ai_connection WHERE organization_id = $1::uuid)";

/// What erases everything a plugin stored for an organization (E11-2). A
/// new plugin adds here its tables, and in [`WITH_DATA`].
fn erasure(plugin: Plugin) -> &'static str {
    match plugin {
        Plugin::Notifications => "DELETE FROM notification WHERE organization_id = $1::uuid",
        Plugin::Email => "DELETE FROM email_preference WHERE organization_id = $1::uuid",
        // Its links go with each repository.
        Plugin::GitHub => "DELETE FROM github_repository WHERE organization_id = $1::uuid",
        // The applications connected stop being so.
        Plugin::Mcp => "DELETE FROM access_token WHERE organization_id = $1::uuid",
        Plugin::Ai => "DELETE FROM ai_connection WHERE organization_id = $1::uuid",
    }
}

/// What each organization chose, in the `plugin_choice` and `chosen_plugin`
/// tables of a PostgreSQL database, and its events in `change_event` (E11-4).
#[derive(Debug, Clone)]
pub struct PostgresPluginChoiceRepository {
    pool: PgPool,
    installed: InstalledPlugins,
}

impl PostgresPluginChoiceRepository {
    pub(super) fn new(pool: PgPool, installed: InstalledPlugins) -> Self {
        Self { pool, installed }
    }
}

impl PluginChoiceRepository for PostgresPluginChoiceRepository {
    fn installed(&self) -> &InstalledPlugins {
        &self.installed
    }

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
        .map(|choice| Some(choice.on(&self.installed)))
    }

    async fn chosen_by_someone(&self) -> Result<Vec<Plugin>, StorageError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT DISTINCT plugin FROM chosen_plugin")
            .fetch_all(&self.pool)
            .await
            .map_err(plugin_storage_error)?;
        let mut plugins = plugins_of(&ids);
        plugins.retain(|plugin| self.installed.has(*plugin));
        Ok(plugins)
    }

    async fn with_data(&self, organization: OrganizationId) -> Result<Vec<Plugin>, StorageError> {
        let ids: Vec<String> = sqlx::query_scalar(WITH_DATA)
            .bind(organization.as_id().to_string())
            .fetch_all(&self.pool)
            .await
            .map_err(plugin_storage_error)?;
        Ok(plugins_of(&ids))
    }

    async fn erase_data(&self, event: &PluginDataErased) -> Result<EraseOutcome, StorageError> {
        let organization = event.organization_id.as_id().to_string();
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(plugin_storage_error)?;
        // Holds the row of the choice, so that none is saved between the
        // look and the erasure.
        sqlx::query("SELECT 1 FROM plugin_choice WHERE organization_id = $1::uuid FOR UPDATE")
            .bind(&organization)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(plugin_storage_error)?;
        let chosen = sqlx::query(
            "SELECT 1 FROM chosen_plugin WHERE organization_id = $1::uuid AND plugin = $2",
        )
        .bind(&organization)
        .bind(event.plugin.id())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(plugin_storage_error)?;
        if chosen.is_some() && self.installed.has(event.plugin) {
            return Ok(EraseOutcome::InUse);
        }
        let erased = sqlx::query(erasure(event.plugin))
            .bind(&organization)
            .execute(&mut *transaction)
            .await
            .map_err(plugin_storage_error)?
            .rows_affected();
        if erased == 0 {
            return Ok(EraseOutcome::Nothing);
        }
        insert_event_row(&mut transaction, plugin_data_event_row(event))
            .await
            .map_err(plugin_storage_error)?;
        transaction.commit().await.map_err(plugin_storage_error)?;
        Ok(EraseOutcome::Erased)
    }

    async fn off_in(&self, project: ProjectId) -> Result<Vec<Plugin>, StorageError> {
        let ids: Vec<String> =
            sqlx::query_scalar("SELECT plugin FROM project_plugin_off WHERE project_id = $1::uuid")
                .bind(project.as_id().to_string())
                .fetch_all(&self.pool)
                .await
                .map_err(plugin_storage_error)?;
        Ok(plugins_of(&ids))
    }

    async fn turn(&self, event: &ProjectPluginTurned) -> Result<TurnOutcome, StorageError> {
        let project = event.project_id.as_id().to_string();
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(plugin_storage_error)?;
        // Holds the row of the project, so that nobody deletes it meanwhile.
        let found = sqlx::query(
            "SELECT 1 FROM project WHERE id = $1::uuid AND organization_id = $2::uuid FOR KEY SHARE",
        )
        .bind(&project)
        .bind(event.organization_id.as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(plugin_storage_error)?;
        if found.is_none() {
            return Ok(TurnOutcome::ProjectGone);
        }
        // Of two at once, only the first changes a row: one event.
        let query = if event.on {
            "DELETE FROM project_plugin_off WHERE project_id = $1::uuid AND plugin = $2"
        } else {
            "INSERT INTO project_plugin_off (project_id, plugin) VALUES ($1::uuid, $2)
             ON CONFLICT (project_id, plugin) DO NOTHING"
        };
        let changed = sqlx::query(query)
            .bind(&project)
            .bind(event.plugin.id())
            .execute(&mut *transaction)
            .await
            .map_err(plugin_storage_error)?;
        if changed.rows_affected() == 0 {
            return Ok(TurnOutcome::Unchanged);
        }
        insert_event_row(&mut transaction, project_plugin_event_row(event))
            .await
            .map_err(plugin_storage_error)?;
        transaction.commit().await.map_err(plugin_storage_error)?;
        Ok(TurnOutcome::Turned)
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
