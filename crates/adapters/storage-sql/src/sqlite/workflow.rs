use std::collections::HashSet;
use std::time::Duration;

use ceiba_workflow::application::ports::{
    SaveNewOutcome, SaveOutcome, StorageError, WorkflowRepository,
};
use ceiba_workflow::domain::{ProjectId, Workflow, WorkflowEvent};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::account::insert_event_row;
use super::{timestamp_from_text, timestamp_to_text};
use crate::WORKFLOW_SAVE_LIMIT;
use crate::error::workflow_storage_error;
use crate::event_row::workflow_event_row;
use crate::workflow_row::{
    StatusColumns, WorkflowColumns, board_mode_to_text, category_to_text, positioned,
    workflow_from_columns,
};

/// Workflows in the `workflow` table of a SQLite database, their statuses
/// in `status` and their events in `change_event` (E5-1).
#[derive(Debug, Clone)]
pub struct SqliteWorkflowRepository {
    pool: SqlitePool,
    save_limit: Duration,
}

impl SqliteWorkflowRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self {
            pool,
            save_limit: WORKFLOW_SAVE_LIMIT,
        }
    }

    /// The same repository, with another limit for the save of a change
    /// instead of [`WORKFLOW_SAVE_LIMIT`]: for the tests of the limit.
    pub fn with_save_limit(self, save_limit: Duration) -> Self {
        Self { save_limit, ..self }
    }
}

/// Writes every status of the workflow with its position: new ones are
/// inserted, the others updated, and the ones no longer in it deleted.
async fn save_statuses(
    transaction: &mut Transaction<'_, Sqlite>,
    workflow: &Workflow,
) -> Result<(), StorageError> {
    let project = workflow.project_id().as_id().to_string();
    let stored: Vec<String> = sqlx::query_scalar("SELECT id FROM status WHERE project_id = ?1")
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
        sqlx::query("DELETE FROM status WHERE id = ?1")
            .bind(id)
            .execute(&mut **transaction)
            .await
            .map_err(workflow_storage_error)?;
    }
    for (position, status) in positioned(workflow) {
        sqlx::query(
            "INSERT INTO status (id, project_id, name, category, position)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE
                 SET name = excluded.name, category = excluded.category,
                     position = excluded.position
                 WHERE status.project_id = excluded.project_id",
        )
        .bind(status.id().as_id().to_string())
        .bind(&project)
        .bind(status.name().as_str())
        .bind(category_to_text(status.category()))
        .bind(position)
        .execute(&mut **transaction)
        .await
        .map_err(workflow_storage_error)?;
    }
    Ok(())
}

async fn insert_events(
    transaction: &mut Transaction<'_, Sqlite>,
    events: &[WorkflowEvent],
) -> Result<(), StorageError> {
    for event in events {
        insert_event_row(transaction, workflow_event_row(event))
            .await
            .map_err(workflow_storage_error)?;
    }
    Ok(())
}

impl WorkflowRepository for SqliteWorkflowRepository {
    async fn save_new(
        &self,
        workflow: &Workflow,
        events: &[WorkflowEvent],
    ) -> Result<SaveNewOutcome, StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(workflow_storage_error)?;
        // The primary key makes check and save one atomic operation: SQLite
        // lets a single writer in at a time.
        let inserted = sqlx::query(
            "INSERT INTO workflow
                 (project_id, organization_id, default_done, board_mode, revision, created_at,
                  updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (project_id) DO NOTHING",
        )
        .bind(workflow.project_id().as_id().to_string())
        .bind(workflow.organization_id().as_id().to_string())
        .bind(workflow.default_done().as_id().to_string())
        .bind(board_mode_to_text(workflow.board_mode()))
        .bind(i64::from(workflow.revision()))
        .bind(timestamp_to_text(workflow.created_at()))
        .bind(timestamp_to_text(workflow.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(workflow_storage_error)?;
        if inserted.rows_affected() == 0 {
            return Ok(SaveNewOutcome::AlreadyExists);
        }
        save_statuses(&mut transaction, workflow).await?;
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(workflow_storage_error)?;
        Ok(SaveNewOutcome::Saved)
    }

    async fn find(&self, project: ProjectId) -> Result<Option<Workflow>, StorageError> {
        let project = project.as_id().to_string();
        let rows = sqlx::query(
            "SELECT w.project_id, w.organization_id, w.default_done, w.board_mode, w.revision,
                    w.created_at, w.updated_at,
                    s.id AS status_id, s.name AS status_name, s.category AS status_category
             FROM workflow w
             LEFT JOIN status s ON s.project_id = w.project_id
             WHERE w.project_id = ?1
             ORDER BY s.position",
        )
        .bind(&project)
        .fetch_all(&self.pool)
        .await
        .map_err(workflow_storage_error)?;
        // One statement sees one snapshot of the database in both engines:
        // the workflow and its statuses are always of the same version,
        // even while another process saves a change.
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
        // Past the limit the save is dropped before its commit, which rolls
        // the transaction back: a removal never commits after its
        // reservation expires (D41). Dropped while committing, the outcome
        // is unknown, and the error says so to the use case, which then
        // releases nothing.
        tokio::time::timeout(self.save_limit, self.save_within_limit(workflow, events))
            .await
            .unwrap_or_else(|_| {
                Err(workflow_storage_error(
                    "the save of the workflow went past its time limit and was rolled back",
                ))
            })
    }
}

impl SqliteWorkflowRepository {
    async fn save_within_limit(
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
        // operation: of two saves of one revision, the second finds none.
        let updated = sqlx::query(
            "UPDATE workflow
             SET default_done = ?1, board_mode = ?2, revision = ?3, updated_at = ?4
             WHERE project_id = ?5 AND revision = ?6",
        )
        .bind(workflow.default_done().as_id().to_string())
        .bind(board_mode_to_text(workflow.board_mode()))
        .bind(i64::from(workflow.revision()))
        .bind(timestamp_to_text(workflow.updated_at()))
        .bind(workflow.project_id().as_id().to_string())
        .bind(i64::from(previous))
        .execute(&mut *transaction)
        .await
        .map_err(workflow_storage_error)?;
        if updated.rows_affected() == 0 {
            return Ok(SaveOutcome::Stale);
        }
        save_statuses(&mut transaction, workflow).await?;
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(workflow_storage_error)?;
        Ok(SaveOutcome::Saved)
    }
}

fn text(row: &SqliteRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(workflow_storage_error)
}

/// The status of a joined row, or `None` for a workflow without statuses.
fn status_from_row(row: &SqliteRow) -> Result<Option<StatusColumns>, StorageError> {
    let id: Option<String> = row.try_get("status_id").map_err(workflow_storage_error)?;
    let Some(id) = id else {
        return Ok(None);
    };
    Ok(Some(StatusColumns {
        id,
        name: text(row, "status_name")?,
        category: text(row, "status_category")?,
    }))
}

fn workflow_from_row(
    row: &SqliteRow,
    statuses: Vec<StatusColumns>,
) -> Result<Workflow, StorageError> {
    let instant = |column: &str| {
        timestamp_from_text(&text(row, column)?)
            .map_err(|error| workflow_storage_error(error.message))
    };
    workflow_from_columns(
        WorkflowColumns {
            project_id: &text(row, "project_id")?,
            organization_id: &text(row, "organization_id")?,
            default_done: &text(row, "default_done")?,
            board_mode: &text(row, "board_mode")?,
            revision: row.try_get("revision").map_err(workflow_storage_error)?,
            created_at: instant("created_at")?,
            updated_at: instant("updated_at")?,
        },
        statuses,
    )
}
