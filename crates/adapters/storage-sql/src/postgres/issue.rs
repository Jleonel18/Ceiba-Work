use ceiba_issues::application::ports::{CreateOutcome, IssueRepository, StorageError};
use ceiba_issues::domain::{
    Issue, IssueDraft, IssueId, ProjectId, RetireAnswer, RetirementMark, StatusId, StatusRetirement,
};
use ceiba_kernel::Timestamp;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::issue_storage_error;
use crate::event_row::issue_event_row;
use crate::issue_row::{
    IssueColumns, RetirementColumns, count_from_column, issue_from_columns, number_from_column,
    retirement_from_columns, type_to_text,
};

const ISSUE_COLUMNS: &str = "id::text AS id, project_id::text AS project_id, \
                             organization_id::text AS organization_id, number, type, title, \
                             description, status_id::text AS status_id, \
                             parent_id::text AS parent_id, reporter_id::text AS reporter_id, \
                             revision, created_at, updated_at";

const RETIREMENT_COLUMNS: &str = "project_id::text AS project_id, status_id::text AS status_id, \
                                  mark_revision, retired";

/// Issues in the `issue` table of a PostgreSQL database, their numbers in
/// `issue_counter`, the decisions about the statuses being removed in
/// `status_retirement` and their events in `change_event` (E4-1, D40, D42).
///
/// The row of the project in `issue_counter` is the lock of the project:
/// creating an issue and deciding about a status take it with their first
/// statement and hold it to the commit. A second one waits, and in READ
/// COMMITTED each statement after the wait sees what the first committed:
/// two creations never take the same number, and of a retirement and a
/// creation at the same time the second sees the issue or the decision of
/// the first. Leaving a function before `commit` rolls everything back.
#[derive(Debug, Clone)]
pub struct PostgresIssueRepository {
    pool: PgPool,
}

impl PostgresIssueRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Takes the lock of the project without spending a number: creates its
/// counter row if it has none (the next number is still 1) or touches it.
async fn lock_project(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO issue_counter (project_id, next_number) VALUES ($1::uuid, 1)
         ON CONFLICT (project_id) DO UPDATE SET next_number = issue_counter.next_number",
    )
    .bind(project.as_id().to_string())
    .execute(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    Ok(())
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(issue_storage_error)
}

fn instant(value: OffsetDateTime) -> Result<Timestamp, StorageError> {
    timestamp_from_sql(value).map_err(|error| issue_storage_error(error.message))
}

fn issue_from_row(row: &PgRow) -> Result<Issue, StorageError> {
    let at = |column: &str| instant(row.try_get(column).map_err(issue_storage_error)?);
    issue_from_columns(IssueColumns {
        id: text(row, "id")?,
        project_id: text(row, "project_id")?,
        organization_id: text(row, "organization_id")?,
        number: row.try_get("number").map_err(issue_storage_error)?,
        issue_type: text(row, "type")?,
        title: text(row, "title")?,
        description: row.try_get("description").map_err(issue_storage_error)?,
        status_id: text(row, "status_id")?,
        parent_id: row.try_get("parent_id").map_err(issue_storage_error)?,
        reporter_id: text(row, "reporter_id")?,
        revision: row.try_get("revision").map_err(issue_storage_error)?,
        created_at: at("created_at")?,
        updated_at: at("updated_at")?,
    })
}

fn retirement_from_row(row: &PgRow) -> Result<StatusRetirement, StorageError> {
    retirement_from_columns(RetirementColumns {
        project_id: text(row, "project_id")?,
        status_id: text(row, "status_id")?,
        mark_revision: row.try_get("mark_revision").map_err(issue_storage_error)?,
        retired: row.try_get("retired").map_err(issue_storage_error)?,
    })
}

/// The decision about the status, read inside `transaction`.
async fn find_decision(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
    status: StatusId,
) -> Result<Option<StatusRetirement>, StorageError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {RETIREMENT_COLUMNS} FROM status_retirement
         WHERE project_id = $1::uuid AND status_id = $2::uuid"
    )))
    .bind(project.as_id().to_string())
    .bind(status.as_id().to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    row.as_ref().map(retirement_from_row).transpose()
}

/// Writes the decision in place of the previous one.
async fn store_decision(
    transaction: &mut Transaction<'_, Postgres>,
    decision: &StatusRetirement,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO status_retirement (project_id, status_id, mark_revision, retired)
         VALUES ($1::uuid, $2::uuid, $3, $4)
         ON CONFLICT (project_id, status_id) DO UPDATE
             SET mark_revision = excluded.mark_revision,
                 retired = excluded.retired",
    )
    .bind(decision.project_id().as_id().to_string())
    .bind(decision.status_id().as_id().to_string())
    .bind(i64::from(decision.mark().revision()))
    .bind(!decision.admits_issues())
    .execute(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    Ok(())
}

async fn insert_issue(
    transaction: &mut Transaction<'_, Postgres>,
    issue: &Issue,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, description, status_id,
              parent_id, reporter_id, revision, created_at, updated_at)
         VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7, $8::uuid, $9::uuid, $10::uuid,
                 $11, $12, $13)",
    )
    .bind(issue.id().as_id().to_string())
    .bind(issue.project_id().as_id().to_string())
    .bind(issue.organization_id().as_id().to_string())
    .bind(i64::from(issue.number().get()))
    .bind(type_to_text(issue.issue_type()))
    .bind(issue.title().as_str())
    .bind(issue.description())
    .bind(issue.status_id().as_id().to_string())
    .bind(issue.parent_id().map(|parent| parent.as_id().to_string()))
    .bind(issue.reporter_id().as_id().to_string())
    .bind(i64::try_from(issue.revision()).map_err(issue_storage_error)?)
    .bind(timestamp_to_sql(issue.created_at()))
    .bind(timestamp_to_sql(issue.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    Ok(())
}

impl IssueRepository for PostgresIssueRepository {
    async fn create(&self, draft: IssueDraft) -> Result<CreateOutcome, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        // First statement: creates the counter with the first issue or
        // advances it, which locks the project until the commit (D40), and
        // answers the number this issue takes.
        let number: i64 = sqlx::query_scalar(
            "INSERT INTO issue_counter (project_id, next_number) VALUES ($1::uuid, 2)
             ON CONFLICT (project_id) DO UPDATE SET next_number = issue_counter.next_number + 1
             RETURNING next_number - 1",
        )
        .bind(draft.project_id().as_id().to_string())
        .fetch_one(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        // After the lock: sees any decision committed before it (D42).
        let decision =
            find_decision(&mut transaction, draft.project_id(), draft.status_id()).await?;
        if decision.is_some_and(|decision| !decision.admits_issues()) {
            // Rolled back, with the advance of the counter: no number was
            // spent.
            return Ok(CreateOutcome::StatusRetired);
        }
        let (issue, event) = draft.numbered(number_from_column(number)?);
        insert_issue(&mut transaction, &issue).await?;
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(CreateOutcome::Created(Box::new((issue, event))))
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Issue>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue WHERE project_id = $1::uuid ORDER BY number"
        )))
        .bind(project.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(issue_storage_error)?;
        rows.iter().map(issue_from_row).collect()
    }

    async fn find(&self, issue: IssueId) -> Result<Option<Issue>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue WHERE id = $1::uuid"
        )))
        .bind(issue.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(issue_storage_error)?;
        row.as_ref().map(issue_from_row).transpose()
    }

    async fn retire(
        &self,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) -> Result<RetireAnswer, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        lock_project(&mut transaction, project).await?;
        let settled = find_decision(&mut transaction, project, status)
            .await?
            .and_then(|decision| decision.settles(mark));
        if let Some(answer) = settled {
            // Rolled back: nothing changes.
            return Ok(answer);
        }
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM issue WHERE project_id = $1::uuid AND status_id = $2::uuid",
        )
        .bind(project.as_id().to_string())
        .bind(status.as_id().to_string())
        .fetch_one(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let decision = StatusRetirement::decide(project, status, mark, count_from_column(count)?);
        store_decision(&mut transaction, &decision).await?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(decision.decision().into())
    }

    async fn find_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<Option<StatusRetirement>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {RETIREMENT_COLUMNS} FROM status_retirement
             WHERE project_id = $1::uuid AND status_id = $2::uuid"
        )))
        .bind(project.as_id().to_string())
        .bind(status.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(issue_storage_error)?;
        row.as_ref().map(retirement_from_row).transpose()
    }
}
