use std::collections::HashMap;

use ceiba_issues::application::ports::{
    CreateOutcome, IssueRepository, ProjectWriters, RecordedVersion, ReleasedSprint,
    RemovedAttachment, SavedAttachment, SavedComment, SavedDeletion, SavedEdit, SavedTransition,
    SavedUnwatch, SavedWatch, StorageError,
};
use ceiba_issues::domain::{
    AccountId, Attachment, AttachmentId, Blockers, Comment, CommentId, Dependency, FileKind,
    HISTORY_KINDS, Issue, IssueDeletion, IssueDraft, IssueEvent, IssueId, IssueTransition,
    MAX_ATTACHMENTS, NeighbourFacts, Placement, ProjectId, RankViolation, RetireAnswer,
    RetirementMark, SprintId, SprintRelease, StatusId, StatusRetirement, VersionId, VersionRelease,
    Watcher, rank_for, waits_in_circle,
};
use ceiba_kernel::{Id, IdGenerator, Timestamp};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{advisory_lock_key, timestamp_from_sql, timestamp_to_sql};
use crate::error::issue_storage_error;
use crate::event_row::{decode_issue_event, issue_event_row};
use crate::issue_row::{
    IssueColumns, RetirementColumns, count_from_column, date_to_text, id_from_text,
    issue_from_columns, number_from_column, priority_to_text, rank_after, rank_from_text,
    retirement_from_columns, type_from_text, type_to_text,
};

const ISSUE_COLUMNS: &str = "id::text AS id, project_id::text AS project_id, \
                             organization_id::text AS organization_id, number, type, title, \
                             description, status_id::text AS status_id, \
                             parent_id::text AS parent_id, assignee_id::text AS assignee_id, \
                             priority, points, to_char(start_date, 'YYYY-MM-DD') AS start_date, \
                             to_char(due_date, 'YYYY-MM-DD') AS due_date, reporter_id::text AS reporter_id, \
                             revision, created_at, updated_at, rank, \
                             sprint_id::text AS sprint_id, version_id::text AS version_id";

const RETIREMENT_COLUMNS: &str = "project_id::text AS project_id, status_id::text AS status_id, \
                                  mark_revision, retired";

/// Issues in the `issue` table of a PostgreSQL database, their labels in
/// `issue_label`, their numbers in `issue_counter`, the decisions about the
/// statuses being removed in `status_retirement` and their events in
/// `change_event` (E4-1, E4-2, D40, D42).
///
/// The row of the project in `issue_counter` is the lock of the project:
/// creating an issue and deciding about a status take it with their first
/// statement and hold it to the commit. A second one waits, and in READ
/// COMMITTED each statement after the wait sees what the first committed:
/// two creations never take the same number, and of a retirement and a
/// creation at the same time the second sees the issue or the decision of
/// the first. Two edits from the same revision are decided by the update
/// itself, which only touches the row at that revision (E4-2). Leaving a
/// function before `commit` rolls everything back.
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

/// The instant of the last watch or unwatch of `issue` by `account` (D50).
async fn last_watch_change(
    transaction: &mut Transaction<'static, Postgres>,
    issue: IssueId,
    account: AccountId,
) -> Result<Option<Timestamp>, StorageError> {
    let last: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT MAX(occurred_at) FROM change_event
         WHERE issue_id = $1 AND kind IN ('IssueWatched', 'IssueUnwatched')
           AND payload ->> 'account_id' = $2",
    )
    .bind(issue.as_id().to_string())
    .bind(account.as_id().to_string())
    .fetch_one(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    last.map(instant).transpose()
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(issue_storage_error)
}

fn instant(value: OffsetDateTime) -> Result<Timestamp, StorageError> {
    timestamp_from_sql(value).map_err(|error| issue_storage_error(error.message))
}

fn points_of(row: &PgRow, column: &str) -> Result<Option<i64>, StorageError> {
    row.try_get::<Option<i64>, _>(column)
        .map_err(issue_storage_error)
}

fn issue_from_row(
    row: &PgRow,
    labels: Vec<String>,
    blockers: Vec<IssueId>,
) -> Result<Issue, StorageError> {
    let at = |column: &str| instant(row.try_get(column).map_err(issue_storage_error)?);
    issue_from_columns(
        IssueColumns {
            id: text(row, "id")?,
            project_id: text(row, "project_id")?,
            organization_id: text(row, "organization_id")?,
            number: row.try_get("number").map_err(issue_storage_error)?,
            issue_type: text(row, "type")?,
            title: text(row, "title")?,
            description: row.try_get("description").map_err(issue_storage_error)?,
            status_id: text(row, "status_id")?,
            parent_id: row.try_get("parent_id").map_err(issue_storage_error)?,
            assignee_id: row.try_get("assignee_id").map_err(issue_storage_error)?,
            priority: row.try_get("priority").map_err(issue_storage_error)?,
            points: points_of(row, "points")?,
            start_date: row.try_get("start_date").map_err(issue_storage_error)?,
            due_date: row.try_get("due_date").map_err(issue_storage_error)?,
            sprint_id: row.try_get("sprint_id").map_err(issue_storage_error)?,
            version_id: row.try_get("version_id").map_err(issue_storage_error)?,
            reporter_id: text(row, "reporter_id")?,
            revision: row.try_get("revision").map_err(issue_storage_error)?,
            created_at: at("created_at")?,
            updated_at: at("updated_at")?,
            rank: text(row, "rank")?,
        },
        labels,
    )
    .map(|issue| issue.with_blockers(Blockers::restore(blockers)))
}

fn retirement_from_row(row: &PgRow) -> Result<StatusRetirement, StorageError> {
    retirement_from_columns(RetirementColumns {
        project_id: text(row, "project_id")?,
        status_id: text(row, "status_id")?,
        mark_revision: row.try_get("mark_revision").map_err(issue_storage_error)?,
        retired: row.try_get("retired").map_err(issue_storage_error)?,
    })
}

/// The labels of each issue of the project, by issue identifier (E4-2).
async fn labels_of_project(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
) -> Result<HashMap<String, Vec<String>>, StorageError> {
    let rows = sqlx::query(
        "SELECT l.issue_id::text AS issue_id, l.label FROM issue_label l
         JOIN issue i ON i.id = l.issue_id
         WHERE i.project_id = $1::uuid AND i.deleted_at IS NULL
         ORDER BY l.issue_id, l.label COLLATE \"C\"",
    )
    .bind(project.as_id().to_string())
    .fetch_all(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    let mut labels: HashMap<String, Vec<String>> = HashMap::new();
    for row in &rows {
        labels
            .entry(text(row, "issue_id")?)
            .or_default()
            .push(text(row, "label")?);
    }
    Ok(labels)
}

/// The labels of one issue (E4-2).
async fn labels_of_issue(
    transaction: &mut Transaction<'_, Postgres>,
    issue: IssueId,
) -> Result<Vec<String>, StorageError> {
    let rows = sqlx::query(
        "SELECT label FROM issue_label WHERE issue_id = $1::uuid ORDER BY label COLLATE \"C\"",
    )
    .bind(issue.as_id().to_string())
    .fetch_all(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    rows.iter().map(|row| text(row, "label")).collect()
}

/// The issues that block each issue of the project, by the identifier of
/// the blocked one (E4-9, D78).
async fn blockers_of_project(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
) -> Result<HashMap<IssueId, Vec<IssueId>>, StorageError> {
    let rows = sqlx::query(
        "SELECT d.blocked_id::text AS blocked_id, d.blocker_id::text AS blocker_id FROM issue_dependency d
         JOIN issue i ON i.id = d.blocked_id
         WHERE i.project_id = $1::uuid",
    )
    .bind(project.as_id().to_string())
    .fetch_all(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    let mut blockers: HashMap<IssueId, Vec<IssueId>> = HashMap::new();
    for row in &rows {
        let id = |column: &str| {
            id_from_text(&text(row, column)?, "issue of a dependency").map(IssueId::new)
        };
        blockers
            .entry(id("blocked_id")?)
            .or_default()
            .push(id("blocker_id")?);
    }
    Ok(blockers)
}

/// The issues that block one issue (E4-9, D78).
async fn blockers_of_issue(
    transaction: &mut Transaction<'_, Postgres>,
    issue: IssueId,
) -> Result<Vec<IssueId>, StorageError> {
    let rows = sqlx::query(
        "SELECT blocker_id::text AS blocker_id FROM issue_dependency WHERE blocked_id = $1::uuid",
    )
    .bind(issue.as_id().to_string())
    .fetch_all(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    rows.iter()
        .map(|row| id_from_text(&text(row, "blocker_id")?, "blocking issue").map(IssueId::new))
        .collect()
}

/// Writes the issues that block `issue` in place of the ones it had, if
/// they are others (E4-9, D78). Answers why they cannot be stored, if so:
/// the caller rolls back.
async fn replace_blockers(
    transaction: &mut Transaction<'_, Postgres>,
    issue: &Issue,
) -> Result<Option<SavedEdit>, StorageError> {
    let stored = Blockers::restore(blockers_of_issue(transaction, issue.id()).await?);
    if stored.as_slice() == issue.blockers() {
        return Ok(None);
    }
    for blocker in issue.blockers() {
        if !parent_seen(transaction, issue.project_id(), Some(*blocker)).await? {
            return Ok(Some(SavedEdit::BlockerGone));
        }
    }
    if !issue.blockers().is_empty() {
        let dependencies: Vec<Dependency> = blockers_of_project(transaction, issue.project_id())
            .await?
            .into_iter()
            .flat_map(|(blocked, blockers)| {
                blockers
                    .into_iter()
                    .map(move |blocker| Dependency { blocker, blocked })
            })
            .collect();
        if waits_in_circle(issue.id(), issue.blockers(), &dependencies) {
            return Ok(Some(SavedEdit::BlockedInCircle));
        }
    }
    sqlx::query("DELETE FROM issue_dependency WHERE blocked_id = $1::uuid")
        .bind(issue.id().as_id().to_string())
        .execute(&mut **transaction)
        .await
        .map_err(issue_storage_error)?;
    for blocker in issue.blockers() {
        sqlx::query(
            "INSERT INTO issue_dependency (blocked_id, blocker_id) VALUES ($1::uuid, $2::uuid)",
        )
        .bind(issue.id().as_id().to_string())
        .bind(blocker.as_id().to_string())
        .execute(&mut **transaction)
        .await
        .map_err(issue_storage_error)?;
    }
    Ok(None)
}

/// Writes the labels of the issue in place of the ones it had (E4-2).
async fn replace_labels(
    transaction: &mut Transaction<'_, Postgres>,
    issue: &Issue,
) -> Result<(), StorageError> {
    sqlx::query("DELETE FROM issue_label WHERE issue_id = $1::uuid")
        .bind(issue.id().as_id().to_string())
        .execute(&mut **transaction)
        .await
        .map_err(issue_storage_error)?;
    for label in issue.labels() {
        sqlx::query("INSERT INTO issue_label (issue_id, label) VALUES ($1::uuid, $2)")
            .bind(issue.id().as_id().to_string())
            .bind(label.as_str())
            .execute(&mut **transaction)
            .await
            .map_err(issue_storage_error)?;
    }
    Ok(())
}

/// The key of the advisory lock of the copy of the writers of a project
/// (D46). A save that checks the copy holds it shared, and recording in the
/// copy holds it alone: a recording waits for the saves under way, and a
/// save sees every recording committed before it, also of an account the
/// copy did not know of (a row lock would not cover a row that is not
/// there).
fn writers_lock(project: ProjectId) -> i64 {
    advisory_lock_key("issue_writer", &project.as_id().to_string())
}

/// Takes the lock of the copy of the writers of the project, shared, as the
/// first statement of a save.
async fn share_writers_lock(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
) -> Result<(), StorageError> {
    sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
        .bind(writers_lock(project))
        .execute(&mut **transaction)
        .await
        .map_err(issue_storage_error)?;
    Ok(())
}

/// The first of `writers` that the copy of the writers of the project knows
/// may not write in it (D46), read inside `transaction`, which holds the
/// lock of the copy of that project ([`share_writers_lock`]).
async fn not_a_writer(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
    writers: &[AccountId],
) -> Result<Option<AccountId>, StorageError> {
    for account in writers {
        let may_write: Option<bool> = sqlx::query_scalar(
            "SELECT may_write FROM issue_writer
             WHERE project_id = $1::uuid AND account_id = $2::uuid",
        )
        .bind(project.as_id().to_string())
        .bind(account.as_id().to_string())
        .fetch_optional(&mut **transaction)
        .await
        .map_err(issue_storage_error)?;
        if may_write == Some(false) {
            return Ok(Some(*account));
        }
    }
    Ok(None)
}

/// Whether `parent` is an issue of the project that is seen (D48), read
/// inside `transaction`. No parent is always fine.
async fn parent_seen(
    transaction: &mut Transaction<'_, Postgres>,
    project: ProjectId,
    parent: Option<IssueId>,
) -> Result<bool, StorageError> {
    let Some(parent) = parent else {
        return Ok(true);
    };
    let seen: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM issue
         WHERE id = $1::uuid AND project_id = $2::uuid AND deleted_at IS NULL",
    )
    .bind(parent.as_id().to_string())
    .bind(project.as_id().to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    Ok(seen.is_some())
}

const COMMENT_COLUMNS: &str = "id::text AS id, issue_id::text AS issue_id,                                 author_id::text AS author_id, body_md, created_at, updated_at";

fn comment_from_row(row: &PgRow) -> Result<Comment, StorageError> {
    let id = |column: &str| -> Result<Id, StorageError> {
        text(row, column)?
            .parse::<Id>()
            .map_err(|_| issue_storage_error("a stored comment identifier is not a UUID"))
    };
    let instant = |column: &str| {
        row.try_get::<OffsetDateTime, _>(column)
            .map_err(issue_storage_error)
            .and_then(instant)
    };
    Ok(Comment::restore(
        CommentId::new(id("id")?),
        IssueId::new(id("issue_id")?),
        AccountId::new(id("author_id")?),
        text(row, "body_md")?,
        instant("created_at")?,
        instant("updated_at")?,
    ))
}

const ATTACHMENT_COLUMNS: &str = "id::text AS id, issue_id::text AS issue_id, \
                                  uploader_id::text AS uploader_id, file_name, media_type, \
                                  size_bytes, created_at";

fn attachment_from_row(row: &PgRow) -> Result<Attachment, StorageError> {
    let id = |column: &str| -> Result<Id, StorageError> {
        text(row, column)?
            .parse::<Id>()
            .map_err(|_| issue_storage_error("a stored attachment identifier is not a UUID"))
    };
    let created_at = row
        .try_get::<OffsetDateTime, _>("created_at")
        .map_err(issue_storage_error)
        .and_then(instant)?;
    let size: i64 = row.try_get("size_bytes").map_err(issue_storage_error)?;
    Ok(Attachment::restore(
        AttachmentId::new(id("id")?),
        IssueId::new(id("issue_id")?),
        AccountId::new(id("uploader_id")?),
        text(row, "file_name")?,
        FileKind::from_media_type(&text(row, "media_type")?),
        u64::try_from(size).map_err(issue_storage_error)?,
        created_at,
    ))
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

/// Whether the closing of the sprint is recorded (E6-3, D56).
async fn sprint_closed(
    transaction: &mut Transaction<'_, Postgres>,
    sprint: SprintId,
) -> Result<bool, StorageError> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM issue_closed_sprint WHERE sprint_id = $1::uuid)",
    )
    .bind(sprint.as_id().to_string())
    .fetch_one(&mut **transaction)
    .await
    .map_err(issue_storage_error)
}

/// Whether the version is recorded as released (E7-1, D84).
async fn version_released(
    transaction: &mut Transaction<'_, Postgres>,
    version: VersionId,
) -> Result<bool, StorageError> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM issue_released_version WHERE version_id = $1::uuid)",
    )
    .bind(version.as_id().to_string())
    .fetch_one(&mut **transaction)
    .await
    .map_err(issue_storage_error)
}

/// The sprint and the version the issue has now, before an edit changes them
/// (D56, D84).
async fn stored_plan(
    transaction: &mut Transaction<'_, Postgres>,
    issue: IssueId,
) -> Result<(Option<String>, Option<String>), StorageError> {
    let plan: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT sprint_id::text, version_id::text FROM issue WHERE id = $1::uuid")
            .bind(issue.as_id().to_string())
            .fetch_optional(&mut **transaction)
            .await
            .map_err(issue_storage_error)?;
    Ok(plan.unwrap_or_default())
}

async fn insert_issue(
    transaction: &mut Transaction<'_, Postgres>,
    issue: &Issue,
) -> Result<(), StorageError> {
    let points = issue.points().map(|points| i64::from(points.get()));
    sqlx::query(
        "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, description, status_id,
              parent_id, assignee_id, priority, points, start_date, due_date, reporter_id,
              revision, created_at, updated_at, rank, sprint_id, version_id)
         VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7, $8::uuid, $9::uuid, $10::uuid,
                 $11, $12, $13::date, $14::date, $15::uuid, $16, $17, $18, $19, $20::uuid,
                 $21::uuid)",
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
    .bind(
        issue
            .assignee_id()
            .map(|account| account.as_id().to_string()),
    )
    .bind(issue.priority().map(priority_to_text))
    .bind(points)
    .bind(issue.start_date().map(date_to_text))
    .bind(issue.due_date().map(date_to_text))
    .bind(issue.reporter_id().as_id().to_string())
    .bind(i64::try_from(issue.revision()).map_err(issue_storage_error)?)
    .bind(timestamp_to_sql(issue.created_at()))
    .bind(timestamp_to_sql(issue.updated_at()))
    .bind(issue.rank().as_str())
    .bind(issue.sprint_id().map(|sprint| sprint.as_id().to_string()))
    .bind(
        issue
            .version_id()
            .map(|version| version.as_id().to_string()),
    )
    .execute(&mut **transaction)
    .await
    .map_err(issue_storage_error)?;
    replace_labels(transaction, issue).await?;
    Ok(())
}

impl IssueRepository for PostgresIssueRepository {
    async fn release_sprint<G: IdGenerator + Sync>(
        &self,
        release: SprintRelease,
        ids: &G,
    ) -> Result<ReleasedSprint, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        // First statement: the lock of the project, as creating, moving and
        // an edit that puts an issue in a sprint take it (D56).
        lock_project(&mut transaction, release.project_id).await?;
        let recorded = sqlx::query(
            "INSERT INTO issue_closed_sprint (sprint_id, project_id, closed_at)
             VALUES ($1::uuid, $2::uuid, $3)
             ON CONFLICT (sprint_id) DO NOTHING",
        )
        .bind(release.sprint.as_id().to_string())
        .bind(release.project_id.as_id().to_string())
        .bind(timestamp_to_sql(release.occurred_at))
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if recorded.rows_affected() == 0 {
            // Rolled back: a delivery repeated moves nothing twice (D29).
            return Ok(ReleasedSprint::AlreadyReleased);
        }
        // The sprint chosen was closed before this release arrived (a
        // delivery retried after a later one): what is left goes to the
        // backlog, never to a closed sprint (D56).
        let release = match release.move_to {
            Some(to) if sprint_closed(&mut transaction, to).await? => release.to_backlog(),
            _ => release,
        };
        // Locked until the commit: an edit that takes an issue out of the
        // sprint without the lock of the project (to the backlog, without a
        // parent) either committed before, and the row no longer matches, or
        // waits and then finds the revision changed (D56).
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue
             WHERE project_id = $1::uuid AND sprint_id = $2::uuid AND deleted_at IS NULL
             ORDER BY number
             FOR UPDATE"
        )))
        .bind(release.project_id.as_id().to_string())
        .bind(release.sprint.as_id().to_string())
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let mut events = Vec::new();
        for row in &rows {
            let id = IssueId::new(id_from_text(&text(row, "id")?, "issue")?);
            let labels = labels_of_issue(&mut transaction, id).await?;
            let blockers = blockers_of_issue(&mut transaction, id).await?;
            let issue = issue_from_row(row, labels, blockers)?;
            if !release.takes(&issue) {
                continue;
            }
            let (moved, event) = release.applied_to(&issue, ids.generate());
            let updated = sqlx::query(
                "UPDATE issue SET sprint_id = $1::uuid, revision = $2, updated_at = $3
                 WHERE id = $4::uuid AND revision = $5",
            )
            .bind(moved.sprint_id().map(|sprint| sprint.as_id().to_string()))
            .bind(i64::try_from(moved.revision()).map_err(issue_storage_error)?)
            .bind(timestamp_to_sql(moved.updated_at()))
            .bind(moved.id().as_id().to_string())
            .bind(i64::try_from(issue.revision()).map_err(issue_storage_error)?)
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
            if updated.rows_affected() == 0 {
                // Changed since it was read: never written over (D56).
                continue;
            }
            insert_event_row(&mut transaction, issue_event_row(&event))
                .await
                .map_err(issue_storage_error)?;
            events.push(event);
        }
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(ReleasedSprint::Released(events))
    }

    async fn release_version<G: IdGenerator + Sync>(
        &self,
        release: VersionRelease,
        ids: &G,
    ) -> Result<RecordedVersion, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        // First statement: the lock of the project, as an edit that puts an
        // issue in a version takes it (D84).
        lock_project(&mut transaction, release.project_id).await?;
        let recorded = sqlx::query(
            "INSERT INTO issue_released_version (version_id, project_id, released_at)
             VALUES ($1::uuid, $2::uuid, $3)
             ON CONFLICT (version_id) DO NOTHING",
        )
        .bind(release.version.as_id().to_string())
        .bind(release.project_id.as_id().to_string())
        .bind(timestamp_to_sql(release.occurred_at))
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if recorded.rows_affected() == 0 {
            // Rolled back: a delivery repeated moves nothing twice (D29).
            return Ok(RecordedVersion::AlreadyRecorded);
        }
        // The version chosen was released before this release arrived: what
        // is open is left without one, never in a released version (D84).
        let release = match release.move_to {
            Some(to) if version_released(&mut transaction, to).await? => release.to_none(),
            _ => release,
        };
        // Locked until the commit: an edit that takes an issue out of the
        // version without the lock of the project either committed before,
        // and the row no longer matches, or waits and then finds the
        // revision changed (D84).
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue
             WHERE project_id = $1::uuid AND version_id = $2::uuid AND deleted_at IS NULL
             ORDER BY number
             FOR UPDATE"
        )))
        .bind(release.project_id.as_id().to_string())
        .bind(release.version.as_id().to_string())
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let mut events = Vec::new();
        for row in &rows {
            let id = IssueId::new(id_from_text(&text(row, "id")?, "issue")?);
            let labels = labels_of_issue(&mut transaction, id).await?;
            let blockers = blockers_of_issue(&mut transaction, id).await?;
            let issue = issue_from_row(row, labels, blockers)?;
            if !release.takes(&issue) {
                continue;
            }
            let (moved, event) = release.applied_to(&issue, ids.generate());
            let updated = sqlx::query(
                "UPDATE issue SET version_id = $1::uuid, revision = $2, updated_at = $3
                 WHERE id = $4::uuid AND revision = $5",
            )
            .bind(
                moved
                    .version_id()
                    .map(|version| version.as_id().to_string()),
            )
            .bind(i64::try_from(moved.revision()).map_err(issue_storage_error)?)
            .bind(timestamp_to_sql(moved.updated_at()))
            .bind(moved.id().as_id().to_string())
            .bind(i64::try_from(issue.revision()).map_err(issue_storage_error)?)
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
            if updated.rows_affected() == 0 {
                // Changed since it was read: never written over (D84).
                continue;
            }
            insert_event_row(&mut transaction, issue_event_row(&event))
                .await
                .map_err(issue_storage_error)?;
            events.push(event);
        }
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(RecordedVersion::Recorded(events))
    }
    async fn create(
        &self,
        draft: IssueDraft,
        writers: &[AccountId],
    ) -> Result<CreateOutcome, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        // First statement: the lock of the copy of the writers (D46).
        share_writers_lock(&mut transaction, draft.project_id()).await?;
        // Then: creates the counter with the first issue or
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
        if let Some(account) = not_a_writer(&mut transaction, draft.project_id(), writers).await? {
            // Rolled back, with the advance of the counter (D46).
            return Ok(CreateOutcome::NotAWriter(account));
        }
        if !parent_seen(&mut transaction, draft.project_id(), draft.parent_id()).await? {
            // Rolled back: the parent was deleted since it was read (D48).
            return Ok(CreateOutcome::ParentGone);
        }
        // Under the lock of the project: the highest rank of it, deleted
        // issues included, so the new issue goes last (E5-4, D54).
        let last_rank: Option<String> =
            sqlx::query_scalar("SELECT max(rank) FROM issue WHERE project_id = $1::uuid")
                .bind(draft.project_id().as_id().to_string())
                .fetch_one(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
        let rank = rank_after(last_rank.as_deref())?;
        let (issue, event) = draft.numbered(number_from_column(number)?, rank);
        insert_issue(&mut transaction, &issue).await?;
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(CreateOutcome::Created(Box::new((issue, event))))
    }

    async fn list(&self, project: ProjectId) -> Result<Vec<Issue>, StorageError> {
        // One snapshot for the issues and their labels: an edit stored
        // between both reads cannot give an issue the labels of another
        // revision (E4-2).
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue
             WHERE project_id = $1::uuid AND deleted_at IS NULL ORDER BY number"
        )))
        .bind(project.as_id().to_string())
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let mut labels = labels_of_project(&mut transaction, project).await?;
        let mut blockers = blockers_of_project(&mut transaction, project).await?;
        transaction.commit().await.map_err(issue_storage_error)?;
        rows.iter()
            .map(|row| {
                let id = text(row, "id")?;
                let labels = labels.remove(&id).unwrap_or_default();
                let blockers = blockers
                    .remove(&IssueId::new(id_from_text(&id, "issue")?))
                    .unwrap_or_default();
                issue_from_row(row, labels, blockers)
            })
            .collect()
    }

    async fn find(&self, issue: IssueId) -> Result<Option<Issue>, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue WHERE id = $1::uuid AND deleted_at IS NULL"
        )))
        .bind(issue.as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let labels = labels_of_issue(&mut transaction, issue).await?;
        let blockers = blockers_of_issue(&mut transaction, issue).await?;
        transaction.commit().await.map_err(issue_storage_error)?;
        issue_from_row(&row, labels, blockers).map(Some)
    }

    async fn edit(
        &self,
        issue: Issue,
        expected_revision: u64,
        events: &[IssueEvent],
        writers: &[AccountId],
    ) -> Result<SavedEdit, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        // First statement: the lock of the copy of the writers (D46).
        share_writers_lock(&mut transaction, issue.project_id()).await?;
        if issue.parent_id().is_some() {
            // The lock of the project, as deleting takes it: a parent is
            // never deleted while an issue goes under it (D48).
            lock_project(&mut transaction, issue.project_id()).await?;
        } else if !issue.blockers().is_empty() {
            // The lock of the project: no other edit closes the circle, and
            // no blocker is deleted, while these are stored (D78).
            lock_project(&mut transaction, issue.project_id()).await?;
        } else if issue.sprint_id().is_some() || issue.version_id().is_some() {
            // The lock of the project, as releasing a closed sprint or a
            // version takes it: no issue goes to one of them while that is
            // recorded (D56, D84).
            lock_project(&mut transaction, issue.project_id()).await?;
        }
        // The sprint and the version it has before the edit: one it keeps is
        // never refused for being closed or released (D56, D84).
        let (sprint_before, version_before) = stored_plan(&mut transaction, issue.id()).await?;
        let points = issue.points().map(|points| i64::from(points.get()));
        let updated = sqlx::query(
            "UPDATE issue
             SET title = $1, description = $2, parent_id = $3::uuid, assignee_id = $4::uuid,
                 priority = $5, points = $6, start_date = $7::date, due_date = $8::date,
                 revision = $9, updated_at = $10, sprint_id = $13::uuid,
                 version_id = $14::uuid
             WHERE id = $11::uuid AND revision = $12 AND deleted_at IS NULL",
        )
        .bind(issue.title().as_str())
        .bind(issue.description())
        .bind(issue.parent_id().map(|parent| parent.as_id().to_string()))
        .bind(
            issue
                .assignee_id()
                .map(|account| account.as_id().to_string()),
        )
        .bind(issue.priority().map(priority_to_text))
        .bind(points)
        .bind(issue.start_date().map(date_to_text))
        .bind(issue.due_date().map(date_to_text))
        .bind(i64::try_from(issue.revision()).map_err(issue_storage_error)?)
        .bind(timestamp_to_sql(issue.updated_at()))
        .bind(issue.id().as_id().to_string())
        .bind(i64::try_from(expected_revision).map_err(issue_storage_error)?)
        .bind(issue.sprint_id().map(|sprint| sprint.as_id().to_string()))
        .bind(
            issue
                .version_id()
                .map(|version| version.as_id().to_string()),
        )
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if updated.rows_affected() == 0 {
            // Rolled back: someone else changed the issue (E4-2).
            return Ok(SavedEdit::Stale);
        }
        if let Some(account) = not_a_writer(&mut transaction, issue.project_id(), writers).await? {
            // Rolled back: the update above is undone (D46).
            return Ok(SavedEdit::NotAWriter(account));
        }
        if !parent_seen(&mut transaction, issue.project_id(), issue.parent_id()).await? {
            // Rolled back: the parent was deleted since it was read (D48).
            return Ok(SavedEdit::ParentGone);
        }
        if let Some(sprint) = issue.sprint_id()
            && sprint_before.as_deref() != Some(sprint.as_id().to_string().as_str())
            && sprint_closed(&mut transaction, sprint).await?
        {
            // Rolled back: the sprint was closed meanwhile (D56).
            return Ok(SavedEdit::SprintClosed);
        }
        if let Some(version) = issue.version_id()
            && version_before.as_deref() != Some(version.as_id().to_string().as_str())
            && version_released(&mut transaction, version).await?
        {
            // Rolled back: the version was released meanwhile (D84).
            return Ok(SavedEdit::VersionReleased);
        }
        if let Some(refused) = replace_blockers(&mut transaction, &issue).await? {
            // Rolled back: a blocker is gone, or waits for it (D78).
            return Ok(refused);
        }
        replace_labels(&mut transaction, &issue).await?;
        for event in events {
            insert_event_row(&mut transaction, issue_event_row(event))
                .await
                .map_err(issue_storage_error)?;
        }
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(SavedEdit::Saved(Box::new(issue)))
    }

    async fn transition(
        &self,
        transition: IssueTransition,
        writers: &[AccountId],
    ) -> Result<SavedTransition, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        let project = transition.project_id();
        // First statement: the lock of the copy of the writers (D46). Then
        // the lock of the project, as creating and retiring take it (D42):
        // a move and a retirement of the same project never run at the same
        // time, and the second sees what the first committed (D47, D54).
        share_writers_lock(&mut transaction, project).await?;
        lock_project(&mut transaction, project).await?;
        // Only a move changes status, and only a move can enter a status
        // that no longer admits issues; reordering inside the same column
        // checks nothing (D42, D54).
        if transition.changes_status() {
            let decision =
                find_decision(&mut transaction, project, transition.to_status_id()).await?;
            if decision.is_some_and(|decision| !decision.admits_issues()) {
                // Rolled back: nothing goes into a retired status (D42).
                return Ok(SavedTransition::StatusRetired);
            }
        }
        // The row of the issue, locked to the commit: an edit committed
        // before is read, and one that comes later waits and then sees the
        // new revision (E4-2).
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ISSUE_COLUMNS} FROM issue WHERE id = $1::uuid AND deleted_at IS NULL FOR UPDATE"
        )))
        .bind(transition.issue_id().as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let Some(row) = row else {
            return Ok(SavedTransition::Stale);
        };
        let labels = labels_of_issue(&mut transaction, transition.issue_id()).await?;
        let blockers = blockers_of_issue(&mut transaction, transition.issue_id()).await?;
        let stored = issue_from_row(&row, labels, blockers)?;
        if stored.status_id() != transition.from_status_id() {
            // Rolled back: someone moved it meanwhile (D47).
            return Ok(SavedTransition::Stale);
        }
        let placement = *transition.placement();
        let rank = match placement {
            Placement::Keep => None,
            Placement::After(neighbour) | Placement::Before(neighbour) => {
                let neighbour_row = sqlx::query(
                    "SELECT id::text AS id, type, status_id::text AS status_id,
                            sprint_id::text AS sprint_id, rank FROM issue
                     WHERE id = $1::uuid AND project_id = $2::uuid AND deleted_at IS NULL",
                )
                .bind(neighbour.as_id().to_string())
                .bind(project.as_id().to_string())
                .fetch_optional(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
                let Some(neighbour_row) = neighbour_row else {
                    // The neighbour is gone or was deleted meanwhile (D54).
                    return Ok(SavedTransition::Stale);
                };
                // Next to itself, or next to an issue outside the column
                // (board) or the sprint (backlog view), is no placement at
                // all (D54, D57). The neighbour row is read without a lock:
                // an edit that takes it to the backlog does not take the
                // lock of the project (D56) and may commit meanwhile. That
                // is harmless: the order stored is the one that committing
                // this first and the edit after would leave (D57.4). The
                // issue itself is locked above.
                let neighbour_facts = NeighbourFacts {
                    id: IssueId::new(id_from_text(&text(&neighbour_row, "id")?, "issue")?),
                    issue_type: type_from_text(&text(&neighbour_row, "type")?)?,
                    status: StatusId::new(id_from_text(
                        &text(&neighbour_row, "status_id")?,
                        "status",
                    )?),
                    sprint: neighbour_row
                        .try_get::<Option<String>, _>("sprint_id")
                        .map_err(issue_storage_error)?
                        .map(|sprint| id_from_text(&sprint, "sprint").map(SprintId::new))
                        .transpose()?,
                };
                if !transition.admits_neighbour(&stored, &neighbour_facts) {
                    return Ok(SavedTransition::Stale);
                }
                let neighbour_rank = rank_from_text(&text(&neighbour_row, "rank")?)?;
                // The contiguous rank of the project, deleted issues
                // included and without the issue that moves: the unique
                // index covers them too, so leaving them out would split a
                // gap that is taken. Compared with `COLLATE "C"` so that it
                // orders byte by byte, as SQLite does (D54).
                let adjacent: Option<String> = if matches!(placement, Placement::After(_)) {
                    sqlx::query_scalar(
                        "SELECT min(rank COLLATE \"C\") FROM issue
                         WHERE project_id = $1::uuid AND rank COLLATE \"C\" > $2 COLLATE \"C\"
                           AND id <> $3::uuid",
                    )
                    .bind(project.as_id().to_string())
                    .bind(neighbour_rank.as_str())
                    .bind(transition.issue_id().as_id().to_string())
                    .fetch_one(&mut *transaction)
                    .await
                    .map_err(issue_storage_error)?
                } else {
                    sqlx::query_scalar(
                        "SELECT max(rank COLLATE \"C\") FROM issue
                         WHERE project_id = $1::uuid AND rank COLLATE \"C\" < $2 COLLATE \"C\"
                           AND id <> $3::uuid",
                    )
                    .bind(project.as_id().to_string())
                    .bind(neighbour_rank.as_str())
                    .bind(transition.issue_id().as_id().to_string())
                    .fetch_one(&mut *transaction)
                    .await
                    .map_err(issue_storage_error)?
                };
                let adjacent = adjacent.as_deref().map(rank_from_text).transpose()?;
                match rank_for(&placement, &neighbour_rank, adjacent.as_ref()) {
                    Ok(rank) => Some(rank),
                    Err(RankViolation::Exhausted) => {
                        // Rolled back: the gap has no room left (D54).
                        return Ok(SavedTransition::RankExhausted);
                    }
                    Err(violation) => {
                        return Err(issue_storage_error(format!(
                            "could not place the issue next to its neighbour: {violation:?}"
                        )));
                    }
                }
            }
        };
        let Some((applied, events)) = transition.applied_to(&stored, rank) else {
            // Rolled back: someone moved it meanwhile (D47).
            return Ok(SavedTransition::Stale);
        };
        if let Some(account) = not_a_writer(&mut transaction, project, writers).await? {
            // Rolled back (D46).
            return Ok(SavedTransition::NotAWriter(account));
        }
        // Only the columns that change: a status change raises the revision
        // and the last update, a reordering touches neither (D54).
        let status_changed = applied.status_id() != stored.status_id();
        let rank_changed = applied.rank() != stored.rank();
        let updated = match (status_changed, rank_changed) {
            (true, true) => sqlx::query(
                "UPDATE issue
                 SET status_id = $1::uuid, revision = $2, updated_at = $3, rank = $4
                 WHERE id = $5::uuid AND status_id = $6::uuid AND revision = $7",
            )
            .bind(applied.status_id().as_id().to_string())
            .bind(i64::try_from(applied.revision()).map_err(issue_storage_error)?)
            .bind(timestamp_to_sql(applied.updated_at()))
            .bind(applied.rank().as_str())
            .bind(applied.id().as_id().to_string())
            .bind(stored.status_id().as_id().to_string())
            .bind(i64::try_from(stored.revision()).map_err(issue_storage_error)?)
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?,
            (true, false) => sqlx::query(
                "UPDATE issue SET status_id = $1::uuid, revision = $2, updated_at = $3
                 WHERE id = $4::uuid AND status_id = $5::uuid AND revision = $6",
            )
            .bind(applied.status_id().as_id().to_string())
            .bind(i64::try_from(applied.revision()).map_err(issue_storage_error)?)
            .bind(timestamp_to_sql(applied.updated_at()))
            .bind(applied.id().as_id().to_string())
            .bind(stored.status_id().as_id().to_string())
            .bind(i64::try_from(stored.revision()).map_err(issue_storage_error)?)
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?,
            (false, true) => sqlx::query("UPDATE issue SET rank = $1 WHERE id = $2::uuid")
                .bind(applied.rank().as_str())
                .bind(applied.id().as_id().to_string())
                .execute(&mut *transaction)
                .await
                .map_err(issue_storage_error)?,
            // Nothing changed: no update and no event.
            (false, false) => return Ok(SavedTransition::Moved(Box::new((applied, events)))),
        };
        if status_changed && updated.rows_affected() == 0 {
            // Rolled back: someone moved it meanwhile (D47).
            return Ok(SavedTransition::Stale);
        }
        // Every event of the change, each in its own row (D54).
        for event in &events {
            insert_event_row(&mut transaction, issue_event_row(event))
                .await
                .map_err(issue_storage_error)?;
        }
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(SavedTransition::Moved(Box::new((applied, events))))
    }

    async fn delete(
        &self,
        deletion: IssueDeletion,
        writers: &[AccountId],
    ) -> Result<SavedDeletion, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        let project = deletion.project_id();
        // The lock of the copy of the writers (D46), then the lock of the
        // project, as creating, moving and retiring take them: a child is
        // never created while its parent is deleted (D48).
        share_writers_lock(&mut transaction, project).await?;
        lock_project(&mut transaction, project).await?;
        let issue = deletion.issue_id().as_id().to_string();
        let seen: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM issue
             WHERE id = $1::uuid AND project_id = $2::uuid AND deleted_at IS NULL",
        )
        .bind(&issue)
        .bind(project.as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(SavedDeletion::Gone);
        }
        let children: Vec<String> = sqlx::query_scalar(
            "SELECT id::text FROM issue WHERE parent_id = $1::uuid AND deleted_at IS NULL
             ORDER BY number",
        )
        .bind(&issue)
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        let children = children
            .iter()
            .map(|child| id_from_text(child, "issue").map(IssueId::new))
            .collect::<Result<Vec<_>, _>>()?;
        let Some(deleted) = deletion.with_children(&children) else {
            return Ok(SavedDeletion::HasChildren);
        };
        if let Some(account) = not_a_writer(&mut transaction, project, writers).await? {
            // Rolled back (D46).
            return Ok(SavedDeletion::NotAWriter(account));
        }
        let mut events = Vec::with_capacity(deleted.len());
        for (issue, event) in deleted {
            let issue = issue.as_id().to_string();
            sqlx::query("UPDATE issue SET deleted_at = $1 WHERE id = $2::uuid")
                .bind(timestamp_to_sql(deletion.occurred_at()))
                .bind(&issue)
                .execute(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
            // It no longer blocks any other, nor is blocked (D78).
            sqlx::query(
                "DELETE FROM issue_dependency WHERE blocked_id = $1::uuid OR blocker_id = $1::uuid",
            )
            .bind(&issue)
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
            insert_event_row(&mut transaction, issue_event_row(&event))
                .await
                .map_err(issue_storage_error)?;
            events.push(event);
        }
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(SavedDeletion::Deleted(events))
    }

    async fn refresh_writer<W: ProjectWriters + Sync>(
        &self,
        project: ProjectId,
        account: AccountId,
        writers: &W,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        // First statement: the lock of the copy of the project, alone, from
        // before asking until the answer is recorded (D46). Two refreshes of
        // the project never overlap, so the one recorded last asked last;
        // and the saves of the project wait, so a save sees every answer
        // recorded before it. Asking runs on other connections: the server
        // gives the question a pool of its own, which the saves waiting for
        // this lock cannot fill.
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(writers_lock(project))
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        let may_write = writers.may_write(project, account).await?;
        sqlx::query(
            "INSERT INTO issue_writer (project_id, account_id, may_write)
             VALUES ($1::uuid, $2::uuid, $3)
             ON CONFLICT (project_id, account_id) DO UPDATE SET may_write = excluded.may_write",
        )
        .bind(project.as_id().to_string())
        .bind(account.as_id().to_string())
        .bind(may_write)
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(may_write)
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
            "SELECT COUNT(*) FROM issue
             WHERE project_id = $1::uuid AND status_id = $2::uuid AND deleted_at IS NULL",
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

    async fn add_comment(
        &self,
        comment: Comment,
        event: IssueEvent,
        writers: &[AccountId],
    ) -> Result<SavedComment, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        let project = event.project_id();
        // The lock of the copy of the writers (D46), shared, and then only
        // the row of the issue, shared: the comment does not wait for, nor
        // hold back, the other issues of the project. A deletion updates
        // that row, so it waits for the comment, or the comment waits for it
        // and then no longer sees the issue: never stored on an issue
        // already deleted (D48).
        share_writers_lock(&mut transaction, project).await?;
        let seen: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM issue
             WHERE id = $1::uuid AND project_id = $2::uuid AND deleted_at IS NULL
             FOR SHARE",
        )
        .bind(comment.issue_id().as_id().to_string())
        .bind(project.as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(SavedComment::IssueGone);
        }
        if let Some(account) = not_a_writer(&mut transaction, project, writers).await? {
            return Ok(SavedComment::NotAWriter(account));
        }
        sqlx::query(
            "INSERT INTO comment (id, issue_id, author_id, body_md, created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6)",
        )
        .bind(comment.id().as_id().to_string())
        .bind(comment.issue_id().as_id().to_string())
        .bind(comment.author_id().as_id().to_string())
        .bind(comment.body())
        .bind(timestamp_to_sql(comment.created_at()))
        .bind(timestamp_to_sql(comment.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(SavedComment::Saved(Box::new((comment, event))))
    }

    async fn list_comments(&self, issue: IssueId) -> Result<Option<Vec<Comment>>, StorageError> {
        // One snapshot for the issue and its comments: a deletion committed
        // between both reads cannot give comments of an issue no longer
        // seen.
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        let seen: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM issue WHERE id = $1::uuid AND deleted_at IS NULL")
                .bind(issue.as_id().to_string())
                .fetch_optional(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(None);
        }
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COMMENT_COLUMNS} FROM comment
             WHERE issue_id = $1::uuid ORDER BY created_at, id"
        )))
        .bind(issue.as_id().to_string())
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        rows.iter()
            .map(comment_from_row)
            .collect::<Result<_, _>>()
            .map(Some)
    }

    async fn add_attachment(
        &self,
        attachment: Attachment,
        content: &[u8],
        event: IssueEvent,
        writers: &[AccountId],
        room: Option<u64>,
    ) -> Result<SavedAttachment, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        let project = event.project_id();
        let issue = attachment.issue_id().as_id().to_string();
        // The locks of a comment (D49), but the row of the issue for itself:
        // two files at the same time are counted one after the other.
        share_writers_lock(&mut transaction, project).await?;
        let seen: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM issue
             WHERE id = $1::uuid AND project_id = $2::uuid AND deleted_at IS NULL
             FOR NO KEY UPDATE",
        )
        .bind(&issue)
        .bind(project.as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(SavedAttachment::IssueGone);
        }
        if let Some(account) = not_a_writer(&mut transaction, project, writers).await? {
            return Ok(SavedAttachment::NotAWriter(account));
        }
        let stored: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM attachment WHERE issue_id = $1::uuid")
                .bind(&issue)
                .fetch_one(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
        if usize::try_from(stored).map_err(issue_storage_error)? >= MAX_ATTACHMENTS {
            return Ok(SavedAttachment::TooMany);
        }
        if let Some(room) = room {
            let organization = event.organization_id().as_id().to_string();
            // Only one file at a time is weighed in each organization. A lock
            // of two numbers, which never meets those of one: it is always
            // the last one taken, so nobody waits in a circle.
            sqlx::query("SELECT pg_advisory_xact_lock(hashtext('attachment'), hashtext($1))")
                .bind(&organization)
                .execute(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
            let weight: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(attachment.size_bytes), 0)::bigint
                 FROM attachment JOIN issue ON issue.id = attachment.issue_id
                 WHERE issue.organization_id = $1::uuid",
            )
            .bind(&organization)
            .fetch_one(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
            let weight = u64::try_from(weight).map_err(issue_storage_error)?;
            if weight.saturating_add(attachment.size()) > room {
                return Ok(SavedAttachment::OrganizationFull);
            }
        }
        let id = attachment.id().as_id().to_string();
        sqlx::query(
            "INSERT INTO attachment
                 (id, issue_id, uploader_id, file_name, media_type, size_bytes, created_at)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7)",
        )
        .bind(&id)
        .bind(&issue)
        .bind(attachment.uploader_id().as_id().to_string())
        .bind(attachment.file_name())
        .bind(attachment.kind().media_type())
        .bind(i64::try_from(attachment.size()).map_err(issue_storage_error)?)
        .bind(timestamp_to_sql(attachment.created_at()))
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        sqlx::query(
            "INSERT INTO attachment_content (attachment_id, content) VALUES ($1::uuid, $2)",
        )
        .bind(&id)
        .bind(content)
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(SavedAttachment::Saved(Box::new((attachment, event))))
    }

    async fn list_attachments(
        &self,
        issue: IssueId,
    ) -> Result<Option<Vec<Attachment>>, StorageError> {
        // One snapshot for the issue and its files, as for its comments.
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        let seen: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM issue WHERE id = $1::uuid AND deleted_at IS NULL")
                .bind(issue.as_id().to_string())
                .fetch_optional(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(None);
        }
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ATTACHMENT_COLUMNS} FROM attachment
             WHERE issue_id = $1::uuid ORDER BY attachment.created_at, attachment.id"
        )))
        .bind(issue.as_id().to_string())
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        rows.iter()
            .map(attachment_from_row)
            .collect::<Result<_, _>>()
            .map(Some)
    }

    async fn read_attachment(
        &self,
        issue: IssueId,
        attachment: AttachmentId,
    ) -> Result<Option<(Attachment, Vec<u8>)>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {ATTACHMENT_COLUMNS}, content
             FROM attachment JOIN attachment_content ON attachment_id = id
             WHERE id = $1::uuid AND issue_id = $2::uuid
               AND EXISTS (SELECT 1 FROM issue
                           WHERE issue.id = $2::uuid AND issue.deleted_at IS NULL)"
        )))
        .bind(attachment.as_id().to_string())
        .bind(issue.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(issue_storage_error)?;
        row.map(|row| {
            let content = row.try_get("content").map_err(issue_storage_error)?;
            Ok((attachment_from_row(&row)?, content))
        })
        .transpose()
    }

    async fn remove_attachment(
        &self,
        attachment: AttachmentId,
        event: IssueEvent,
        writers: &[AccountId],
    ) -> Result<RemovedAttachment, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        let project = event.project_id();
        share_writers_lock(&mut transaction, project).await?;
        // Its content goes with its row.
        let removed = sqlx::query(
            "DELETE FROM attachment
             WHERE id = $1::uuid AND issue_id = $2::uuid
               AND EXISTS (SELECT 1 FROM issue
                           WHERE issue.id = $2::uuid AND issue.project_id = $3::uuid
                             AND issue.deleted_at IS NULL)",
        )
        .bind(attachment.as_id().to_string())
        .bind(event.issue_id().as_id().to_string())
        .bind(project.as_id().to_string())
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if removed.rows_affected() == 0 {
            return Ok(RemovedAttachment::Gone);
        }
        if let Some(account) = not_a_writer(&mut transaction, project, writers).await? {
            // Rolled back (D46).
            return Ok(RemovedAttachment::NotAWriter(account));
        }
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(RemovedAttachment::Removed(Box::new(event)))
    }

    async fn watch(&self, watcher: Watcher, event: IssueEvent) -> Result<SavedWatch, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        let issue = watcher.issue_id();
        let project = event.project_id();
        let seen: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM issue
             WHERE id = $1::uuid AND project_id = $2::uuid AND deleted_at IS NULL
             FOR SHARE",
        )
        .bind(issue.as_id().to_string())
        .bind(project.as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(SavedWatch::IssueGone);
        }
        let inserted = sqlx::query(
            "INSERT INTO watcher (issue_id, account_id, created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3, $3)
             ON CONFLICT (issue_id, account_id) DO NOTHING",
        )
        .bind(issue.as_id().to_string())
        .bind(watcher.account_id().as_id().to_string())
        .bind(timestamp_to_sql(watcher.since()))
        .execute(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if inserted.rows_affected() == 0 {
            return Ok(SavedWatch::AlreadyWatching);
        }
        // Read after the insert: a change of this pair it waited for is
        // committed and seen by now. Never its instant; the preference
        // starts when its event says (D50).
        let previous = last_watch_change(&mut transaction, issue, watcher.account_id()).await?;
        let event = event.occurring_after(previous);
        if event.occurred_at() != watcher.since() {
            sqlx::query(
                "UPDATE watcher SET created_at = $3, updated_at = $3
                 WHERE issue_id = $1::uuid AND account_id = $2::uuid",
            )
            .bind(issue.as_id().to_string())
            .bind(watcher.account_id().as_id().to_string())
            .bind(timestamp_to_sql(event.occurred_at()))
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        }
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(SavedWatch::Watched(Box::new(event)))
    }

    async fn unwatch(
        &self,
        issue: IssueId,
        account: AccountId,
        event: IssueEvent,
    ) -> Result<SavedUnwatch, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        let seen: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM issue
             WHERE id = $1::uuid AND project_id = $2::uuid AND deleted_at IS NULL
             FOR SHARE",
        )
        .bind(issue.as_id().to_string())
        .bind(event.project_id().as_id().to_string())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(SavedUnwatch::IssueGone);
        }
        let removed =
            sqlx::query("DELETE FROM watcher WHERE issue_id = $1::uuid AND account_id = $2::uuid")
                .bind(issue.as_id().to_string())
                .bind(account.as_id().to_string())
                .execute(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
        if removed.rows_affected() == 0 {
            return Ok(SavedUnwatch::NotWatching);
        }
        // Read after the delete, for the same reason as watching (D50).
        let previous = last_watch_change(&mut transaction, issue, account).await?;
        let event = event.occurring_after(previous);
        insert_event_row(&mut transaction, issue_event_row(&event))
            .await
            .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        Ok(SavedUnwatch::Unwatched(Box::new(event)))
    }

    async fn list_watchers(&self, issue: IssueId) -> Result<Option<Vec<Watcher>>, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        let seen: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM issue WHERE id = $1::uuid AND deleted_at IS NULL")
                .bind(issue.as_id().to_string())
                .fetch_optional(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(None);
        }
        let rows = sqlx::query(
            "SELECT account_id::text AS account_id, created_at FROM watcher
             WHERE issue_id = $1::uuid ORDER BY created_at, account_id",
        )
        .bind(issue.as_id().to_string())
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        rows.iter()
            .map(|row| {
                let account_id = text(row, "account_id")?
                    .parse::<Id>()
                    .map_err(|_| issue_storage_error("stored watcher account id is not a UUID"))?;
                let since = instant(row.try_get("created_at").map_err(issue_storage_error)?)?;
                Ok(Watcher::new(issue, AccountId::new(account_id), since))
            })
            .collect::<Result<_, StorageError>>()
            .map(Some)
    }

    async fn history(
        &self,
        issue: IssueId,
        after: Option<Id>,
        limit: usize,
    ) -> Result<Option<Vec<IssueEvent>>, StorageError> {
        // One placeholder per kind: a kind added to the history breaks this
        // destructuring at compile time instead of being left out.
        let [
            created,
            field_changed,
            transitioned,
            commented,
            attached,
            removed,
        ] = HISTORY_KINDS;
        let mut transaction = self.pool.begin().await.map_err(issue_storage_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *transaction)
            .await
            .map_err(issue_storage_error)?;
        let seen: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM issue WHERE id = $1::uuid AND deleted_at IS NULL")
                .bind(issue.as_id().to_string())
                .fetch_optional(&mut *transaction)
                .await
                .map_err(issue_storage_error)?;
        if seen.is_none() {
            return Ok(None);
        }
        let rows = sqlx::query(
            // Keyset after the cursor event of this issue's history; an
            // unknown cursor compares with NULL and gives nothing (D50).
            // Ordered by the uuid column, as the keyset compares it.
            "SELECT id::text AS id, kind, payload::text AS payload, occurred_at
             FROM change_event
             WHERE issue_id = $1 AND kind IN ($2, $3, $4, $5, $6, $7)
               AND ($8::uuid IS NULL OR (occurred_at, id) > (
                   SELECT pivot.occurred_at, pivot.id FROM change_event pivot
                   WHERE pivot.id = $8::uuid AND pivot.issue_id = $1
                     AND pivot.kind IN ($2, $3, $4, $5, $6, $7)))
             ORDER BY occurred_at, change_event.id
             LIMIT $9",
        )
        .bind(issue.as_id().to_string())
        .bind(created)
        .bind(field_changed)
        .bind(transitioned)
        .bind(commented)
        .bind(attached)
        .bind(removed)
        .bind(after.map(|cursor| cursor.to_string()))
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&mut *transaction)
        .await
        .map_err(issue_storage_error)?;
        transaction.commit().await.map_err(issue_storage_error)?;
        rows.iter()
            .map(|row| {
                let event_id = text(row, "id")?;
                let kind = text(row, "kind")?;
                let payload = text(row, "payload")?;
                let occurred_at =
                    instant(row.try_get("occurred_at").map_err(issue_storage_error)?)?;
                decode_issue_event(&kind, &event_id, &payload, occurred_at)
            })
            .collect::<Result<_, _>>()
            .map(Some)
    }
}
