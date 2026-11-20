use ceiba_issues::application::ports::{
    CreateOutcome, IssueRepository, ReserveOutcome, StorageError,
};
use ceiba_issues::domain::{
    Issue, IssueDraft, IssueId, ProjectId, ReservationId, StatusId, StatusRetirement,
};
use ceiba_kernel::Timestamp;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::account::insert_event_row;
use super::{timestamp_from_text, timestamp_to_text};
use crate::error::issue_storage_error;
use crate::event_row::issue_event_row;
use crate::issue_row::{
    IssueColumns, RetirementColumns, issue_from_columns, number_from_column,
    retirement_from_columns, type_to_text,
};

const ISSUE_COLUMNS: &str = "id, project_id, organization_id, number, type, title, description, \
                             status_id, parent_id, reporter_id, revision, created_at, updated_at";

const RETIREMENT_COLUMNS: &str =
    "project_id, status_id, reservation_id, reserved_until, stale_before, retired";

/// Issues in the `issue` table of a SQLite database, their numbers in
/// `issue_counter`, the marks of the statuses being removed in
/// `status_retirement` and their events in `change_event` (E4-1, D40, D41).
///
/// SQLite lets one writer in at a time. Every operation that changes rows
/// starts with `BEGIN IMMEDIATE`, which takes that single write lock before
/// anything is read and holds it to the commit: two creations never take
/// the same number, and a reservation and a creation in the same project
/// never decide on the same stale rows; the second sees what the first
/// stored. Leaving a function before `commit` rolls everything back.
#[derive(Debug, Clone)]
pub struct SqliteIssueRepository {
    pool: SqlitePool,
}

impl SqliteIssueRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    async fn begin_immediate(&self) -> Result<Transaction<'static, Sqlite>, StorageError> {
        self.pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(issue_storage_error)
    }
}

fn text(row: &SqliteRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(issue_storage_error)
}

fn optional_instant(row: &SqliteRow, column: &str) -> Result<Option<Timestamp>, StorageError> {
    let text: Option<String> = row.try_get(column).map_err(issue_storage_error)?;
    text.map(|text| timestamp_from_text(&text).map_err(|error| issue_storage_error(error.message)))
        .transpose()
}

fn issue_from_row(row: &SqliteRow) -> Result<Issue, StorageError> {
    let instant = |column: &str| {
        timestamp_from_text(&text(row, column)?).map_err(|error| issue_storage_error(error.message))
    };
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
        created_at: instant("created_at")?,
        updated_at: instant("updated_at")?,
    })
}

fn retirement_from_row(row: &SqliteRow) -> Result<StatusRetirement, StorageError> {
    retirement_from_columns(RetirementColumns {
        project_id: text(row, "project_id")?,
        status_id: text(row, "status_id")?,
        reservation_id: row.try_get("reservation_id").map_err(issue_storage_error)?,
        reserved_until: optional_instant(row, "reserved_until")?,
        stale_before: optional_instant(row, "stale_before")?,
        retired: row.try_get("retired").map_err(issue_storage_error)?,
    })
}

/// The mark of the status, read inside `transaction`.
async fn find_mark(
    transaction: &mut Transaction<'_, Sqlite>,
    project: ProjectId,
    status: StatusId,
) -> Result<Option<StatusRetirement>, StorageError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {RETIREMENT_COLUMNS} FROM status_retirement
         WHERE project_id = ?1 AND status_id = ?2"
    )))
    .bind(project.as_id().to_string())
    .bind(status.as_id().to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    row.as_ref().map(retirement_from_row).transpose()
}

/// Writes the mark as the domain left it.
async fn store_mark(
    transaction: &mut Transaction<'_, Sqlite>,
    mark: &StatusRetirement,
) -> Result<(), StorageError> {
    let reservation = mark.reservation();
    sqlx::query(
        "INSERT INTO status_retirement
             (project_id, status_id, reservation_id, reserved_until, stale_before, retired)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (project_id, status_id) DO UPDATE
             SET reservation_id = excluded.reservation_id,
                 reserved_until = excluded.reserved_until,
                 stale_before = excluded.stale_before,
                 retired = excluded.retired",
    )
    .bind(mark.project_id().as_id().to_string())
    .bind(mark.status_id().as_id().to_string())
    .bind(reservation.map(|reservation| reservation.id.as_id().to_string()))
    .bind(reservation.map(|reservation| timestamp_to_text(reservation.until)))
    .bind(mark.stale_before().map(timestamp_to_text))
    .bind(mark.is_retired())
    .execute(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    Ok(())
}

async fn insert_issue(
    transaction: &mut Transaction<'_, Sqlite>,
    issue: &Issue,
) -> Result<(), StorageError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO issue ({ISSUE_COLUMNS})
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
    )))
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
    .bind(timestamp_to_text(issue.created_at()))
    .bind(timestamp_to_text(issue.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    Ok(())
}

impl IssueRepository for SqliteIssueRepository {
    async fn create(
        &self,
        draft: IssueDraft,
        read_at: Timestamp,
    ) -> Result<CreateOutcome, StorageError> {
        let mut transaction = self.begin_immediate().await?;
        let mark = find_mark(&mut transaction, draft.project_id(), draft.status_id()).await?;
        if mark.is_some_and(|mark| mark.refuses(read_at)) {
            // Rolled back: no number was spent (D41).
            return Ok(CreateOutcome::StatusRetired);
        }
        // Creates the counter with the first issue or advances it, and
        // answers the number this issue takes (D40).
        let number: i64 = sqlx::query_scalar(
            "INSERT INTO issue_counter (project_id, next_number) VALUES (?1, 2)
             ON CONFLICT (project_id) DO UPDATE SET next_number = issue_counter.next_number + 1
             RETURNING next_number - 1",
        )
        .bind(draft.project_id().as_id().to_string())
        .fetch_one(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let (issue, event) = draft.numbered(number_from_column(number)?);
        insert_issue(&mut transaction, &issue).await?;
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(CreateOutcome::Created(Box::new((issue, event))))
    }

    async fn find(&self, issue: IssueId) -> Result<Option<Issue>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue WHERE id = ?1"
        )))
        .bind(issue.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(issue_storage_error)?;
        row.as_ref().map(issue_from_row).transpose()
    }

    async fn reserve_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
        reservation: ReservationId,
        now: Timestamp,
    ) -> Result<ReserveOutcome, StorageError> {
        let mut transaction = self.begin_immediate().await?;
        let has_issues: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM issue WHERE project_id = ?1 AND status_id = ?2)",
        )
        .bind(project.as_id().to_string())
        .bind(status.as_id().to_string())
        .fetch_one(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if has_issues {
            return Ok(ReserveOutcome::HasIssues);
        }
        let (mark, reserved) = match find_mark(&mut transaction, project, status).await? {
            Some(mut mark) => match mark.reserve(reservation, now) {
                Ok(reserved) => (mark, reserved),
                Err(refusal) => return Ok(ReserveOutcome::Refused(refusal)),
            },
            None => StatusRetirement::reserved(project, status, reservation, now),
        };
        store_mark(&mut transaction, &mark).await?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(ReserveOutcome::Reserved(reserved))
    }

    async fn release_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
        reservation: ReservationId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let mut transaction = self.begin_immediate().await?;
        let Some(mut mark) = find_mark(&mut transaction, project, status).await? else {
            return Ok(());
        };
        mark.release(reservation, now);
        store_mark(&mut transaction, &mark).await?;
        transaction.commit().await.map_err(issue_storage_error)
    }

    async fn confirm_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<(), StorageError> {
        let mut transaction = self.begin_immediate().await?;
        let mut mark = find_mark(&mut transaction, project, status)
            .await?
            .unwrap_or_else(|| StatusRetirement::retired(project, status));
        mark.confirm();
        store_mark(&mut transaction, &mark).await?;
        transaction.commit().await.map_err(issue_storage_error)
    }

    async fn find_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<Option<StatusRetirement>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {RETIREMENT_COLUMNS} FROM status_retirement
             WHERE project_id = ?1 AND status_id = ?2"
        )))
        .bind(project.as_id().to_string())
        .bind(status.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(issue_storage_error)?;
        row.as_ref().map(retirement_from_row).transpose()
    }
}
