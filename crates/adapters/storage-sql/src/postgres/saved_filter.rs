use ceiba_kernel::Timestamp;
use ceiba_search::application::ports::{FilterSave, SavedFilterRepository, StorageError};
use ceiba_search::domain::{
    AccountId, FilterEvent, FilterId, Language, MAX_FILTERS_PER_OWNER, ProjectId, SavedFilter,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{advisory_lock_key, timestamp_from_sql, timestamp_to_sql};
use crate::error::search_storage_error;
use crate::event_row::filter_event_row;
use crate::saved_filter_row::{SavedFilterColumns, columns_to_text, filter_from_columns};

const COLUMNS: &str = "id::text AS id, organization_id::text AS organization_id, \
                       project_id::text AS project_id, owner_id::text AS owner_id, name, query, \
                       columns, shared, revision, created_at, updated_at";

/// Saved filters and their events in the PostgreSQL database (E8-2).
#[derive(Debug, Clone)]
pub struct PostgresSavedFilterRepository {
    pool: PgPool,
}

impl PostgresSavedFilterRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn begin(&self) -> Result<Transaction<'static, Postgres>, StorageError> {
        self.pool.begin().await.map_err(search_storage_error)
    }
}

/// Takes the advisory lock of the filters of a person in a project until the
/// transaction ends, so that two saves at once do not pass the limit. Must be
/// the first statement of the transaction.
async fn lock_owner(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
    owner: AccountId,
) -> Result<(), StorageError> {
    let key = format!("{}:{}", project.as_id(), owner.as_id());
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(advisory_lock_key("saved_filter", &key))
        .execute(&mut **transaction)
        .await
        .map_err(search_storage_error)?;
    Ok(())
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(search_storage_error)
}

fn instant(value: OffsetDateTime) -> Result<Timestamp, StorageError> {
    timestamp_from_sql(value).map_err(|error| search_storage_error(error.message))
}

fn filter_from_row(row: &PgRow) -> Result<SavedFilter, StorageError> {
    filter_from_columns(SavedFilterColumns {
        id: text(row, "id")?,
        organization_id: text(row, "organization_id")?,
        project_id: text(row, "project_id")?,
        owner_id: text(row, "owner_id")?,
        name: text(row, "name")?,
        query: text(row, "query")?,
        columns: text(row, "columns")?,
        shared: row.try_get("shared").map_err(search_storage_error)?,
        revision: row.try_get("revision").map_err(search_storage_error)?,
        created_at: instant(row.try_get("created_at").map_err(search_storage_error)?)?,
        updated_at: instant(row.try_get("updated_at").map_err(search_storage_error)?)?,
    })
}

/// Stores the event of a change with it, in the same transaction.
async fn commit(
    mut transaction: Transaction<'_, Postgres>,
    event: &FilterEvent,
) -> Result<(), StorageError> {
    insert_event_row(&mut transaction, filter_event_row(event))
        .await
        .map_err(search_storage_error)?;
    transaction.commit().await.map_err(search_storage_error)
}

impl SavedFilterRepository for PostgresSavedFilterRepository {
    async fn create(
        &self,
        filter: SavedFilter,
        event: FilterEvent,
    ) -> Result<FilterSave, StorageError> {
        let mut transaction = self.begin().await?;
        lock_owner(&mut transaction, filter.project_id(), filter.owner_id()).await?;
        // Counted in the transaction of the insert: the lock makes
        // another save of this person wait until it ends.
        let held: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM saved_filter WHERE project_id = $1::uuid AND owner_id = $2::uuid",
        )
        .bind(filter.project_id().as_id().to_string())
        .bind(filter.owner_id().as_id().to_string())
        .fetch_one(&mut *transaction)
        .await
        .map_err(search_storage_error)?;
        if usize::try_from(held).map_err(search_storage_error)? >= MAX_FILTERS_PER_OWNER {
            return Ok(FilterSave::TooMany);
        }
        sqlx::query(
            "INSERT INTO saved_filter
                 (id, organization_id, project_id, owner_id, name, query, columns, shared,
                  revision, created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(filter.id().as_id().to_string())
        .bind(filter.organization_id().as_id().to_string())
        .bind(filter.project_id().as_id().to_string())
        .bind(filter.owner_id().as_id().to_string())
        .bind(filter.name().as_str())
        .bind(filter.query().written(Language::English))
        .bind(columns_to_text(filter.columns()))
        .bind(filter.is_shared())
        .bind(i64::try_from(filter.revision()).map_err(search_storage_error)?)
        .bind(timestamp_to_sql(filter.created_at()))
        .bind(timestamp_to_sql(filter.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(search_storage_error)?;
        commit(transaction, &event).await?;
        Ok(FilterSave::Saved(Box::new(filter)))
    }

    async fn find(&self, filter: FilterId) -> Result<Option<SavedFilter>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM saved_filter WHERE id = $1::uuid"
        )))
        .bind(filter.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(search_storage_error)?;
        row.as_ref().map(filter_from_row).transpose()
    }

    async fn list(
        &self,
        project: ProjectId,
        viewer: AccountId,
    ) -> Result<Vec<SavedFilter>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM saved_filter
             WHERE project_id = $1::uuid AND (owner_id = $2::uuid OR shared)"
        )))
        .bind(project.as_id().to_string())
        .bind(viewer.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(search_storage_error)?;
        rows.iter().map(filter_from_row).collect()
    }

    async fn save(
        &self,
        filter: SavedFilter,
        expected_revision: u64,
        event: FilterEvent,
    ) -> Result<FilterSave, StorageError> {
        let mut transaction = self.begin().await?;
        let updated = sqlx::query(
            "UPDATE saved_filter
             SET name = $1, query = $2, columns = $3, shared = $4, revision = $5, updated_at = $6
             WHERE id = $7::uuid AND revision = $8",
        )
        .bind(filter.name().as_str())
        .bind(filter.query().written(Language::English))
        .bind(columns_to_text(filter.columns()))
        .bind(filter.is_shared())
        .bind(i64::try_from(filter.revision()).map_err(search_storage_error)?)
        .bind(timestamp_to_sql(filter.updated_at()))
        .bind(filter.id().as_id().to_string())
        .bind(i64::try_from(expected_revision).map_err(search_storage_error)?)
        .execute(&mut *transaction)
        .await
        .map_err(search_storage_error)?;
        if updated.rows_affected() == 0 {
            return Ok(FilterSave::ChangedMeanwhile);
        }
        commit(transaction, &event).await?;
        Ok(FilterSave::Saved(Box::new(filter)))
    }

    async fn delete(
        &self,
        filter: FilterId,
        expected_revision: u64,
        event: FilterEvent,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.begin().await?;
        let deleted = sqlx::query("DELETE FROM saved_filter WHERE id = $1::uuid AND revision = $2")
            .bind(filter.as_id().to_string())
            .bind(i64::try_from(expected_revision).map_err(search_storage_error)?)
            .execute(&mut *transaction)
            .await
            .map_err(search_storage_error)?;
        if deleted.rows_affected() == 0 {
            return Ok(false);
        }
        commit(transaction, &event).await?;
        Ok(true)
    }
}
