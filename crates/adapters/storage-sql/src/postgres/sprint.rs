use ceiba_planning::application::ports::{
    SavedSprintClose, SavedSprintEdit, SavedSprintStart, SprintRepository, StorageError,
};
use ceiba_planning::domain::{ProjectId, Sprint, SprintEvent, SprintId};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{advisory_lock_key, timestamp_from_sql, timestamp_to_sql};
use crate::error::planning_storage_error;
use crate::event_row::sprint_event_row;
use crate::sprint_row::{SprintColumns, sprint_from_columns};

/// Sprints of projects and their events in the PostgreSQL database (E6-1).
#[derive(Debug, Clone)]
pub struct PostgresSprintRepository {
    pool: PgPool,
}

impl PostgresSprintRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(planning_storage_error)
}

fn optional_text(row: &PgRow, column: &str) -> Result<Option<String>, StorageError> {
    row.try_get(column).map_err(planning_storage_error)
}

fn instant(value: OffsetDateTime) -> Result<ceiba_kernel::Timestamp, StorageError> {
    timestamp_from_sql(value).map_err(|error| planning_storage_error(error.message))
}

fn sprint_from_row(row: &PgRow) -> Result<Sprint, StorageError> {
    sprint_from_columns(SprintColumns {
        id: text(row, "id")?,
        organization_id: text(row, "organization_id")?,
        project_id: text(row, "project_id")?,
        name: text(row, "name")?,
        goal: optional_text(row, "goal")?,
        start_date: optional_text(row, "start_date")?,
        end_date: optional_text(row, "end_date")?,
        state: text(row, "state")?,
        revision: row.try_get("revision").map_err(planning_storage_error)?,
        created_at: instant(row.try_get("created_at").map_err(planning_storage_error)?)?,
        updated_at: instant(row.try_get("updated_at").map_err(planning_storage_error)?)?,
    })
}

async fn insert_sprint(
    transaction: &mut Transaction<'_, Postgres>,
    sprint: &Sprint,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO sprint
             (id, organization_id, project_id, name, goal, start_date, end_date, state, revision,
              created_at, updated_at)
         VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6::date, $7::date, $8, $9, $10, $11)",
    )
    .bind(sprint.id().as_id().to_string())
    .bind(sprint.organization_id().as_id().to_string())
    .bind(sprint.project_id().as_id().to_string())
    .bind(sprint.name().as_str())
    .bind(sprint.goal().map(|goal| goal.as_str()))
    .bind(sprint.start_date().map(|date| date.to_string()))
    .bind(sprint.end_date().map(|date| date.to_string()))
    .bind(sprint.state().as_str())
    .bind(i64::try_from(sprint.revision()).map_err(planning_storage_error)?)
    .bind(timestamp_to_sql(sprint.created_at()))
    .bind(timestamp_to_sql(sprint.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(planning_storage_error)?;
    Ok(())
}

/// Holds the starts of the sprints of a project until the transaction ends;
/// a close takes it too, for the sprint its issues go to.
async fn lock_starts(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
) -> Result<(), StorageError> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(advisory_lock_key(
            "sprint_start",
            &project.as_id().to_string(),
        ))
        .execute(&mut **transaction)
        .await
        .map_err(planning_storage_error)?;
    Ok(())
}

impl SprintRepository for PostgresSprintRepository {
    async fn create(&self, sprint: Sprint, event: SprintEvent) -> Result<(), StorageError> {
        let mut transaction = self.pool.begin().await.map_err(planning_storage_error)?;
        insert_sprint(&mut transaction, &sprint).await?;
        insert_event_row(&mut transaction, sprint_event_row(&event))
            .await
            .map_err(planning_storage_error)?;
        transaction.commit().await.map_err(planning_storage_error)
    }

    async fn find(&self, sprint: SprintId) -> Result<Option<Sprint>, StorageError> {
        let row = sqlx::query(
            "SELECT id::text AS id, organization_id::text AS organization_id,
                    project_id::text AS project_id, name, goal,
                    to_char(start_date, 'YYYY-MM-DD') AS start_date,
                    to_char(end_date, 'YYYY-MM-DD') AS end_date, state, revision,
                    created_at, updated_at
             FROM sprint WHERE id = $1::uuid",
        )
        .bind(sprint.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(planning_storage_error)?;
        row.as_ref().map(sprint_from_row).transpose()
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Sprint>, StorageError> {
        let rows = sqlx::query(
            "SELECT id::text AS id, organization_id::text AS organization_id,
                    project_id::text AS project_id, name, goal,
                    to_char(start_date, 'YYYY-MM-DD') AS start_date,
                    to_char(end_date, 'YYYY-MM-DD') AS end_date, state, revision,
                    created_at, updated_at
             FROM sprint WHERE project_id = $1::uuid
             ORDER BY created_at, id",
        )
        .bind(project.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(planning_storage_error)?;
        rows.iter().map(sprint_from_row).collect()
    }

    async fn edit(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        event: SprintEvent,
    ) -> Result<SavedSprintEdit, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(planning_storage_error)?;
        let updated = sqlx::query(
            "UPDATE sprint
             SET name = $1, goal = $2, start_date = $3::date, end_date = $4::date, state = $5,
                 revision = $6, updated_at = $7
             WHERE id = $8::uuid AND revision = $9",
        )
        .bind(sprint.name().as_str())
        .bind(sprint.goal().map(|goal| goal.as_str()))
        .bind(sprint.start_date().map(|date| date.to_string()))
        .bind(sprint.end_date().map(|date| date.to_string()))
        .bind(sprint.state().as_str())
        .bind(i64::try_from(sprint.revision()).map_err(planning_storage_error)?)
        .bind(timestamp_to_sql(sprint.updated_at()))
        .bind(sprint.id().as_id().to_string())
        .bind(i64::try_from(expected_revision).map_err(planning_storage_error)?)
        .execute(&mut *transaction)
        .await
        .map_err(planning_storage_error)?;
        if updated.rows_affected() == 0 {
            return Ok(SavedSprintEdit::ChangedMeanwhile);
        }
        insert_event_row(&mut transaction, sprint_event_row(&event))
            .await
            .map_err(planning_storage_error)?;
        transaction.commit().await.map_err(planning_storage_error)?;
        Ok(SavedSprintEdit::Saved(Box::new(sprint)))
    }

    async fn start(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        parallel: bool,
        event: SprintEvent,
    ) -> Result<SavedSprintStart, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(planning_storage_error)?;
        // One start at a time in each project: the second sees the first.
        lock_starts(&mut transaction, sprint.project_id()).await?;
        let updated = sqlx::query(
            "UPDATE sprint
             SET state = $1, revision = $2, updated_at = $3
             WHERE id = $4::uuid AND revision = $5",
        )
        .bind(sprint.state().as_str())
        .bind(i64::try_from(sprint.revision()).map_err(planning_storage_error)?)
        .bind(timestamp_to_sql(sprint.updated_at()))
        .bind(sprint.id().as_id().to_string())
        .bind(i64::try_from(expected_revision).map_err(planning_storage_error)?)
        .execute(&mut *transaction)
        .await
        .map_err(planning_storage_error)?;
        if updated.rows_affected() == 0 {
            return Ok(SavedSprintStart::ChangedMeanwhile);
        }
        if !parallel {
            let another: Option<i32> = sqlx::query_scalar(
                "SELECT 1 FROM sprint
                 WHERE project_id = $1::uuid AND id <> $2::uuid AND state = 'active' LIMIT 1",
            )
            .bind(sprint.project_id().as_id().to_string())
            .bind(sprint.id().as_id().to_string())
            .fetch_optional(&mut *transaction)
            .await
            .map_err(planning_storage_error)?;
            if another.is_some() {
                // Rolled back (D53, D86).
                return Ok(SavedSprintStart::AnotherSprintActive);
            }
        }
        insert_event_row(&mut transaction, sprint_event_row(&event))
            .await
            .map_err(planning_storage_error)?;
        transaction.commit().await.map_err(planning_storage_error)?;
        Ok(SavedSprintStart::Saved(Box::new(sprint)))
    }

    async fn close(
        &self,
        sprint: Sprint,
        expected_revision: u64,
        move_to: Option<SprintId>,
        event: SprintEvent,
    ) -> Result<SavedSprintClose, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(planning_storage_error)?;
        // No start comes between the check of the destination and the save.
        lock_starts(&mut transaction, sprint.project_id()).await?;
        let updated = sqlx::query(
            "UPDATE sprint
             SET state = $1, revision = $2, updated_at = $3
             WHERE id = $4::uuid AND revision = $5",
        )
        .bind(sprint.state().as_str())
        .bind(i64::try_from(sprint.revision()).map_err(planning_storage_error)?)
        .bind(timestamp_to_sql(sprint.updated_at()))
        .bind(sprint.id().as_id().to_string())
        .bind(i64::try_from(expected_revision).map_err(planning_storage_error)?)
        .execute(&mut *transaction)
        .await
        .map_err(planning_storage_error)?;
        if updated.rows_affected() == 0 {
            return Ok(SavedSprintClose::ChangedMeanwhile);
        }
        if let Some(destination) = move_to {
            let planned: Option<i32> = sqlx::query_scalar(
                "SELECT 1 FROM sprint
                 WHERE id = $1::uuid AND project_id = $2::uuid AND state = 'planned'",
            )
            .bind(destination.as_id().to_string())
            .bind(sprint.project_id().as_id().to_string())
            .fetch_optional(&mut *transaction)
            .await
            .map_err(planning_storage_error)?;
            if planned.is_none() {
                // Rolled back (D56, D86).
                return Ok(SavedSprintClose::DestinationNotPlanned);
            }
        }
        insert_event_row(&mut transaction, sprint_event_row(&event))
            .await
            .map_err(planning_storage_error)?;
        transaction.commit().await.map_err(planning_storage_error)?;
        Ok(SavedSprintClose::Saved(Box::new(sprint)))
    }
}
