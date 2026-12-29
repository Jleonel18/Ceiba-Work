use std::collections::HashSet;

use ceiba_workflow::application::ports::{
    SaveNewOutcome, SaveOutcome, StorageError, WorkflowRepository,
};
use ceiba_workflow::domain::{ProjectId, Workflow, WorkflowEvent};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::workflow_storage_error;
use crate::event_row::workflow_event_row;
use crate::workflow_row::{
    StatusColumns, WorkflowColumns, board_mode_to_text, category_to_text, positioned,
    positioned_columns, workflow_from_columns,
};

/// Workflows in the `workflow` table of a PostgreSQL database, their statuses
/// in `status`, the columns of the board in `board_column` (E5-5) and their
/// events in `change_event` (E5-1).
#[derive(Debug, Clone)]
pub struct PostgresWorkflowRepository {
    pool: PgPool,
}

impl PostgresWorkflowRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Writes every status of the workflow with its position: new ones are
/// inserted, the others updated, and the ones no longer in it deleted.
async fn save_statuses(
    transaction: &mut Transaction<'_, Postgres>,
    workflow: &Workflow,
) -> Result<(), StorageError> {
    let project = workflow.project_id().as_id().to_string();
    let stored: Vec<String> =
        sqlx::query_scalar("SELECT id::text FROM status WHERE project_id = $1::uuid")
            .bind(&project)
            .fetch_all(&mut **transaction)
            .await
            .map_err(workflow_storage_error)?;
    let kept: HashSet<String> = workflow
        .statuses()
        .iter()
        .map(|status| status.id().as_id().to_string())
        .collect();
    for id in stored.iter().filter(|id| !kept.contains(*id)) {
        sqlx::query("DELETE FROM status WHERE id = $1::uuid")
            .bind(id)
            .execute(&mut **transaction)
            .await
            .map_err(workflow_storage_error)?;
    }
    for (position, column, status) in positioned(workflow) {
        sqlx::query(
            "INSERT INTO status
                 (id, project_id, name, category, position, retiring_since, board_column)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7)
             ON CONFLICT (id) DO UPDATE
                 SET name = excluded.name, category = excluded.category,
                     position = excluded.position, retiring_since = excluded.retiring_since,
                     board_column = excluded.board_column
                 WHERE status.project_id = excluded.project_id",
        )
        .bind(status.id().as_id().to_string())
        .bind(&project)
        .bind(status.name().as_str())
        .bind(category_to_text(status.category()))
        .bind(position)
        .bind(status.retiring().map(|mark| i64::from(mark.revision())))
        .bind(column)
        .execute(&mut **transaction)
        .await
        .map_err(workflow_storage_error)?;
    }
    Ok(())
}

/// Writes the columns of the board again, all of them.
async fn save_columns(
    transaction: &mut Transaction<'_, Postgres>,
    workflow: &Workflow,
) -> Result<(), StorageError> {
    let project = workflow.project_id().as_id().to_string();
    sqlx::query("DELETE FROM board_column WHERE project_id = $1::uuid")
        .bind(&project)
        .execute(&mut **transaction)
        .await
        .map_err(workflow_storage_error)?;
    for (position, name, wip_limit) in positioned_columns(workflow) {
        sqlx::query(
            "INSERT INTO board_column (project_id, position, name, wip_limit)
             VALUES ($1::uuid, $2, $3, $4)",
        )
        .bind(&project)
        .bind(position)
        .bind(name)
        .bind(wip_limit)
        .execute(&mut **transaction)
        .await
        .map_err(workflow_storage_error)?;
    }
    Ok(())
}

async fn insert_events(
    transaction: &mut Transaction<'_, Postgres>,
    events: &[WorkflowEvent],
) -> Result<(), StorageError> {
    for event in events {
        insert_event_row(transaction, workflow_event_row(event))
            .await
            .map_err(workflow_storage_error)?;
    }
    Ok(())
}

impl WorkflowRepository for PostgresWorkflowRepository {
    async fn save_new(
        &self,
        workflow: &Workflow,
        events: &[WorkflowEvent],
    ) -> Result<SaveNewOutcome, StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(workflow_storage_error)?;
        // The primary key makes check and save one atomic operation: of two
        // inserts for one project, the second waits for the first to commit
        // and then finds it.
        let inserted = sqlx::query(
            "INSERT INTO workflow
                 (project_id, organization_id, default_done, board_mode, revision, created_at,
                  updated_at)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7)
             ON CONFLICT (project_id) DO NOTHING",
        )
        .bind(workflow.project_id().as_id().to_string())
        .bind(workflow.organization_id().as_id().to_string())
        .bind(workflow.default_done().as_id().to_string())
        .bind(board_mode_to_text(workflow.board_mode()))
        .bind(i64::from(workflow.revision()))
        .bind(timestamp_to_sql(workflow.created_at()))
        .bind(timestamp_to_sql(workflow.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(workflow_storage_error)?;
        if inserted.rows_affected() == 0 {
            return Ok(SaveNewOutcome::AlreadyExists);
        }
        save_statuses(&mut transaction, workflow).await?;
        save_columns(&mut transaction, workflow).await?;
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(workflow_storage_error)?;
        Ok(SaveNewOutcome::Saved)
    }

    async fn find(&self, project: ProjectId) -> Result<Option<Workflow>, StorageError> {
        let project = project.as_id().to_string();
        let rows = sqlx::query(
            "SELECT w.project_id::text AS project_id,
                    w.organization_id::text AS organization_id,
                    w.default_done::text AS default_done, w.board_mode, w.revision,
                    w.created_at, w.updated_at,
                    s.id::text AS status_id, s.name AS status_name,
                    s.category AS status_category,
                    s.retiring_since AS status_retiring_since,
                    s.board_column AS status_board_column,
                    c.position AS column_position, c.name AS column_name,
                    c.wip_limit AS column_wip_limit,
                    (SELECT COUNT(*) FROM board_column n WHERE n.project_id = w.project_id)
                        AS column_count
             FROM workflow w
             LEFT JOIN status s ON s.project_id = w.project_id
             LEFT JOIN board_column c
                 ON c.project_id = s.project_id AND c.position = s.board_column
             WHERE w.project_id = $1::uuid
             ORDER BY s.position",
        )
        .bind(&project)
        .fetch_all(&self.pool)
        .await
        .map_err(workflow_storage_error)?;
        // One statement sees one snapshot of the database in both engines:
        // the workflow, its statuses and its columns are always of the same
        // version, even while another process saves a change.
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        let statuses = rows
            .iter()
            .filter_map(|row| status_from_row(row).transpose())
            .collect::<Result<Vec<_>, _>>()?;
        workflow_from_row(first, statuses).map(Some)
    }

    async fn save(
        &self,
        workflow: &Workflow,
        events: &[WorkflowEvent],
    ) -> Result<SaveOutcome, StorageError> {
        let previous = workflow
            .revision()
            .checked_sub(1)
            .ok_or_else(|| workflow_storage_error("a changed workflow has a revision above 1"))?;
        let mut transaction = self.pool.begin().await.map_err(workflow_storage_error)?;
        // The revision in the condition makes check and save one atomic
        // operation: of two saves of one revision, the second waits for the
        // first to commit and then finds none.
        let updated = sqlx::query(
            "UPDATE workflow
             SET default_done = $1::uuid, board_mode = $2, revision = $3, updated_at = $4
             WHERE project_id = $5::uuid AND revision = $6",
        )
        .bind(workflow.default_done().as_id().to_string())
        .bind(board_mode_to_text(workflow.board_mode()))
        .bind(i64::from(workflow.revision()))
        .bind(timestamp_to_sql(workflow.updated_at()))
        .bind(workflow.project_id().as_id().to_string())
        .bind(i64::from(previous))
        .execute(&mut *transaction)
        .await
        .map_err(workflow_storage_error)?;
        if updated.rows_affected() == 0 {
            return Ok(SaveOutcome::Stale);
        }
        save_statuses(&mut transaction, workflow).await?;
        save_columns(&mut transaction, workflow).await?;
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(workflow_storage_error)?;
        Ok(SaveOutcome::Saved)
    }
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(workflow_storage_error)
}

/// The status of a joined row, or `None` for a workflow without statuses.
fn status_from_row(row: &PgRow) -> Result<Option<StatusColumns>, StorageError> {
    let id: Option<String> = row.try_get("status_id").map_err(workflow_storage_error)?;
    let Some(id) = id else {
        return Ok(None);
    };
    Ok(Some(StatusColumns {
        id,
        name: text(row, "status_name")?,
        category: text(row, "status_category")?,
        retiring_since: row
            .try_get("status_retiring_since")
            .map_err(workflow_storage_error)?,
        board_column: row
            .try_get("status_board_column")
            .map_err(workflow_storage_error)?,
        column_position: row
            .try_get("column_position")
            .map_err(workflow_storage_error)?,
        column_name: row.try_get("column_name").map_err(workflow_storage_error)?,
        column_wip_limit: row
            .try_get("column_wip_limit")
            .map_err(workflow_storage_error)?,
    }))
}

fn workflow_from_row(row: &PgRow, statuses: Vec<StatusColumns>) -> Result<Workflow, StorageError> {
    let instant = |column: &str| {
        let value: OffsetDateTime = row.try_get(column).map_err(workflow_storage_error)?;
        timestamp_from_sql(value).map_err(|error| workflow_storage_error(error.message))
    };
    workflow_from_columns(
        WorkflowColumns {
            project_id: &text(row, "project_id")?,
            organization_id: &text(row, "organization_id")?,
            default_done: &text(row, "default_done")?,
            board_mode: &text(row, "board_mode")?,
            column_count: row
                .try_get("column_count")
                .map_err(workflow_storage_error)?,
            revision: row.try_get("revision").map_err(workflow_storage_error)?,
            created_at: instant("created_at")?,
            updated_at: instant("updated_at")?,
        },
        statuses,
    )
}
