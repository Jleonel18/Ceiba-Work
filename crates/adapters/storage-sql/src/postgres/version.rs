use ceiba_kernel::Timestamp;
use ceiba_planning::application::ports::{SavedVersion, StorageError, VersionRepository};
use ceiba_planning::domain::{ProjectId, Version, VersionEvent, VersionId};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::planning_storage_error;
use crate::event_row::version_event_row;
use crate::version_row::{VersionColumns, is_name_conflict, version_from_columns};

const COLUMNS: &str = "id::text AS id, organization_id::text AS organization_id, \
                       project_id::text AS project_id, name, description, \
                       to_char(release_date, 'YYYY-MM-DD') AS release_date, state, revision, \
                       released_at, created_at, updated_at";

/// Versions of projects and their events in the PostgreSQL database (E7-1).
#[derive(Debug, Clone)]
pub struct PostgresVersionRepository {
    pool: PgPool,
}

impl PostgresVersionRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn begin(&self) -> Result<Transaction<'static, Postgres>, StorageError> {
        self.pool.begin().await.map_err(planning_storage_error)
    }
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(planning_storage_error)
}

fn optional_text(row: &PgRow, column: &str) -> Result<Option<String>, StorageError> {
    row.try_get(column).map_err(planning_storage_error)
}

fn instant(value: OffsetDateTime) -> Result<Timestamp, StorageError> {
    timestamp_from_sql(value).map_err(|error| planning_storage_error(error.message))
}

fn version_from_row(row: &PgRow) -> Result<Version, StorageError> {
    let released_at: Option<OffsetDateTime> =
        row.try_get("released_at").map_err(planning_storage_error)?;
    version_from_columns(VersionColumns {
        id: text(row, "id")?,
        organization_id: text(row, "organization_id")?,
        project_id: text(row, "project_id")?,
        name: text(row, "name")?,
        description: optional_text(row, "description")?,
        release_date: optional_text(row, "release_date")?,
        state: text(row, "state")?,
        revision: row.try_get("revision").map_err(planning_storage_error)?,
        released_at: released_at.map(instant).transpose()?,
        created_at: instant(row.try_get("created_at").map_err(planning_storage_error)?)?,
        updated_at: instant(row.try_get("updated_at").map_err(planning_storage_error)?)?,
    })
}

/// Stores the event of a change with it, in the same transaction.
async fn commit(
    mut transaction: Transaction<'_, Postgres>,
    version: Version,
    event: &VersionEvent,
) -> Result<SavedVersion, StorageError> {
    insert_event_row(&mut transaction, version_event_row(event))
        .await
        .map_err(planning_storage_error)?;
    transaction.commit().await.map_err(planning_storage_error)?;
    Ok(SavedVersion::Saved(Box::new(version)))
}

impl VersionRepository for PostgresVersionRepository {
    async fn create(
        &self,
        version: Version,
        event: VersionEvent,
    ) -> Result<SavedVersion, StorageError> {
        let mut transaction = self.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO version
                 (id, organization_id, project_id, name, name_key, description, release_date,
                  state, revision, released_at, created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7::date, $8, $9, $10, $11, $12)",
        )
        .bind(version.id().as_id().to_string())
        .bind(version.organization_id().as_id().to_string())
        .bind(version.project_id().as_id().to_string())
        .bind(version.name().as_str())
        .bind(version.name().key())
        .bind(version.description().map(|text| text.as_str()))
        .bind(version.release_date().map(|date| date.to_string()))
        .bind(version.state().as_str())
        .bind(i64::try_from(version.revision()).map_err(planning_storage_error)?)
        .bind(version.released_at().map(timestamp_to_sql))
        .bind(timestamp_to_sql(version.created_at()))
        .bind(timestamp_to_sql(version.updated_at()))
        .execute(&mut *transaction)
        .await;
        match inserted {
            Ok(_) => commit(transaction, version, &event).await,
            Err(error) if is_name_conflict(&error) => Ok(SavedVersion::NameTaken),
            Err(error) => Err(planning_storage_error(error)),
        }
    }

    async fn find(&self, version: VersionId) -> Result<Option<Version>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM version WHERE id = $1::uuid"
        )))
        .bind(version.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(planning_storage_error)?;
        row.as_ref().map(version_from_row).transpose()
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Version>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM version WHERE project_id = $1::uuid
             ORDER BY created_at, id"
        )))
        .bind(project.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(planning_storage_error)?;
        rows.iter().map(version_from_row).collect()
    }

    async fn save(
        &self,
        version: Version,
        expected_revision: u64,
        event: VersionEvent,
    ) -> Result<SavedVersion, StorageError> {
        let mut transaction = self.begin().await?;
        let updated = sqlx::query(
            "UPDATE version
             SET name = $1, name_key = $2, description = $3, release_date = $4::date, state = $5,
                 revision = $6, released_at = $7, updated_at = $8
             WHERE id = $9::uuid AND revision = $10",
        )
        .bind(version.name().as_str())
        .bind(version.name().key())
        .bind(version.description().map(|text| text.as_str()))
        .bind(version.release_date().map(|date| date.to_string()))
        .bind(version.state().as_str())
        .bind(i64::try_from(version.revision()).map_err(planning_storage_error)?)
        .bind(version.released_at().map(timestamp_to_sql))
        .bind(timestamp_to_sql(version.updated_at()))
        .bind(version.id().as_id().to_string())
        .bind(i64::try_from(expected_revision).map_err(planning_storage_error)?)
        .execute(&mut *transaction)
        .await;
        match updated {
            Ok(updated) if updated.rows_affected() == 0 => Ok(SavedVersion::ChangedMeanwhile),
            Ok(_) => commit(transaction, version, &event).await,
            Err(error) if is_name_conflict(&error) => Ok(SavedVersion::NameTaken),
            Err(error) => Err(planning_storage_error(error)),
        }
    }
}
