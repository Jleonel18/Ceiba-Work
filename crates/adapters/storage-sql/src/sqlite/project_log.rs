use ceiba_insights::application::ports::{ProjectLog, StorageError};
use ceiba_insights::domain::{Activity, ProjectId};
use ceiba_kernel::Id;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use super::timestamp_from_text;
use crate::activity_row::{ACTIVITY_KINDS, ActivityColumns, activity_from_columns};
use crate::error::insights_storage_error;

/// What happened in each project, read from the events of the SQLite
/// database (E10-2, D96).
#[derive(Debug, Clone)]
pub struct SqliteProjectLog {
    pool: SqlitePool,
}

impl SqliteProjectLog {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn activity_from_row(row: &SqliteRow) -> Result<Activity, StorageError> {
    let occurred_at: String = row.try_get("occurred_at").map_err(insights_storage_error)?;
    activity_from_columns(&ActivityColumns {
        id: row.try_get("id").map_err(insights_storage_error)?,
        kind: row.try_get("kind").map_err(insights_storage_error)?,
        payload: row.try_get("payload").map_err(insights_storage_error)?,
        occurred_at: timestamp_from_text(&occurred_at)
            .map_err(|error| insights_storage_error(error.message))?,
        issue_number: row
            .try_get("issue_number")
            .map_err(insights_storage_error)?,
    })
}

impl ProjectLog for SqliteProjectLog {
    async fn activity(
        &self,
        project: ProjectId,
        after: Option<Id>,
        limit: usize,
    ) -> Result<Vec<Activity>, StorageError> {
        // The cursor is compared by its place, whatever became of its issue
        // since; one that is not of the project compares with NULL and gives
        // nothing. `+kind` keeps the index of the project, already in order.
        let rows = sqlx::query(
            "SELECT id, kind, payload, occurred_at,
                    (SELECT json_extract(born.payload, '$.number') FROM change_event born
                     WHERE born.issue_id = e.issue_id AND born.kind = 'IssueCreated')
                        AS issue_number
             FROM change_event e
             WHERE json_extract(payload, '$.project_id') = ?1
               AND +kind IN (SELECT value FROM json_each(?2))
               AND (issue_id IS NULL OR kind = 'IssueDeleted' OR NOT EXISTS (
                   SELECT 1 FROM change_event gone
                   WHERE gone.issue_id = e.issue_id AND gone.kind = 'IssueDeleted'))
               AND (?3 IS NULL OR (occurred_at, id) < (
                   SELECT pivot.occurred_at, pivot.id FROM change_event pivot
                   WHERE pivot.id = ?3
                     AND json_extract(pivot.payload, '$.project_id') = ?1))
             ORDER BY occurred_at DESC, id DESC
             LIMIT ?4",
        )
        .bind(project.as_id().to_string())
        .bind(ACTIVITY_KINDS)
        .bind(after.map(|cursor| cursor.to_string()))
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(insights_storage_error)?;
        rows.iter().map(activity_from_row).collect()
    }
}
