//! How issues and the decisions about retiring statuses are written to and
//! read from their rows, shared by both engines (E4-1, D40, D42).

use ceiba_issues::application::ports::StorageError;
use ceiba_issues::domain::{
    AccountId, Issue, IssueDate, IssueId, IssueNumber, IssuePoints, IssueTitle, IssueType, Labels,
    OrganizationId, Priority, ProjectId, Rank, RetirementDecision, RetirementMark, SprintId,
    StatusId, StatusRetirement, VersionId,
};
use ceiba_kernel::{Id, Timestamp};

use crate::error::issue_storage_error;

pub(crate) fn type_to_text(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "epic",
        IssueType::Story => "story",
        IssueType::Task => "task",
        IssueType::Bug => "bug",
        IssueType::Subtask => "subtask",
    }
}

pub(crate) fn type_from_text(text: &str) -> Result<IssueType, StorageError> {
    match text {
        "epic" => Ok(IssueType::Epic),
        "story" => Ok(IssueType::Story),
        "task" => Ok(IssueType::Task),
        "bug" => Ok(IssueType::Bug),
        "subtask" => Ok(IssueType::Subtask),
        other => Err(issue_storage_error(format!(
            "stored issue type {other:?} is not known"
        ))),
    }
}

pub(crate) fn id_from_text(id: &str, what: &str) -> Result<Id, StorageError> {
    id.parse()
        .map_err(|_| issue_storage_error(format!("stored {what} id {id:?} is not a UUID")))
}

/// A number read from the counter or from an issue.
pub(crate) fn number_from_column(number: i64) -> Result<IssueNumber, StorageError> {
    u32::try_from(number)
        .ok()
        .and_then(IssueNumber::new)
        .ok_or_else(|| issue_storage_error(format!("stored issue number {number} is not valid")))
}

/// A rank read from its stored text (E5-4, D54). An empty or malformed text
/// is an error: the migration fills every row and a creation always writes
/// one, so an invalid rank is never sorted as if it were a position.
pub(crate) fn rank_from_text(text: &str) -> Result<Rank, StorageError> {
    Rank::parse(text).map_err(|violation| {
        issue_storage_error(format!(
            "stored issue rank {text:?} is not valid: {violation:?}"
        ))
    })
}

/// The rank of a new issue: after `max`, the highest rank of its project,
/// deleted issues included, or the middle of the empty project (E5-4, D54).
pub(crate) fn rank_after(max: Option<&str>) -> Result<Rank, StorageError> {
    let max = max.map(rank_from_text).transpose()?;
    Rank::between(max.as_ref(), None).map_err(|violation| {
        issue_storage_error(format!(
            "no rank fits after the last issue of the project: {violation:?}"
        ))
    })
}

/// The values of an `issue` row, as both engines read them.
pub(crate) struct IssueColumns {
    pub id: String,
    pub project_id: String,
    pub organization_id: String,
    pub number: i64,
    pub issue_type: String,
    pub title: String,
    pub description: Option<String>,
    pub status_id: String,
    pub parent_id: Option<String>,
    pub assignee_id: Option<String>,
    pub priority: Option<String>,
    pub points: Option<i64>,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub sprint_id: Option<String>,
    pub version_id: Option<String>,
    pub reporter_id: String,
    pub revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub rank: String,
}

/// The priority as it is stored (E4-2).
pub(crate) fn priority_to_text(priority: Priority) -> &'static str {
    priority.as_str()
}

fn priority_from_text(text: &str) -> Option<Priority> {
    Priority::parse(text)
}

/// A date as it is stored: `2026-12-31` (E4-2).
pub(crate) fn date_to_text(date: IssueDate) -> String {
    date.to_string()
}

pub(crate) fn date_from_text(text: &str) -> Result<IssueDate, StorageError> {
    IssueDate::parse(text)
        .map_err(|_| issue_storage_error(format!("stored date {text:?} is not valid")))
}

/// The points as they are stored: a whole number, zero or more (E4-2).
pub(crate) fn points_from_column(points: i64) -> Result<IssuePoints, StorageError> {
    u32::try_from(points)
        .map(IssuePoints::new)
        .map_err(|_| issue_storage_error(format!("stored points {points} are not valid")))
}

pub(crate) fn issue_from_columns(
    columns: IssueColumns,
    labels: Vec<String>,
) -> Result<Issue, StorageError> {
    let title = IssueTitle::new(&columns.title).map_err(|violation| {
        issue_storage_error(format!(
            "stored issue title {:?} is not valid: {violation:?}",
            columns.title
        ))
    })?;
    let revision = u64::try_from(columns.revision)
        .ok()
        .filter(|revision| *revision >= 1)
        .ok_or_else(|| {
            issue_storage_error(format!(
                "stored issue revision {} is not valid",
                columns.revision
            ))
        })?;
    let parent_id = columns
        .parent_id
        .as_deref()
        .map(|parent| id_from_text(parent, "parent issue").map(IssueId::new))
        .transpose()?;
    let assignee_id = columns
        .assignee_id
        .as_deref()
        .map(|account| id_from_text(account, "assignee").map(AccountId::new))
        .transpose()?;
    let priority = columns
        .priority
        .as_deref()
        .map(|priority| {
            priority_from_text(priority).ok_or_else(|| {
                issue_storage_error(format!("stored priority {priority:?} is not known"))
            })
        })
        .transpose()?;
    let points = columns.points.map(points_from_column).transpose()?;
    let start_date = columns
        .start_date
        .as_deref()
        .map(date_from_text)
        .transpose()?;
    let due_date = columns
        .due_date
        .as_deref()
        .map(date_from_text)
        .transpose()?;
    let sprint_id = columns
        .sprint_id
        .as_deref()
        .map(|sprint| id_from_text(sprint, "sprint").map(SprintId::new))
        .transpose()?;
    let version_id = columns
        .version_id
        .as_deref()
        .map(|version| id_from_text(version, "version").map(VersionId::new))
        .transpose()?;
    let labels = Labels::new(&labels).map_err(|violation| {
        issue_storage_error(format!("stored labels are not valid: {violation:?}"))
    })?;
    Ok(Issue::restore(
        IssueId::new(id_from_text(&columns.id, "issue")?),
        ProjectId::new(id_from_text(&columns.project_id, "project")?),
        OrganizationId::new(id_from_text(&columns.organization_id, "organization")?),
        number_from_column(columns.number)?,
        type_from_text(&columns.issue_type)?,
        title,
        columns.description,
        StatusId::new(id_from_text(&columns.status_id, "status")?),
        parent_id,
        assignee_id,
        priority,
        points,
        labels,
        start_date,
        due_date,
        sprint_id,
        AccountId::new(id_from_text(&columns.reporter_id, "reporter")?),
        columns.created_at,
        columns.updated_at,
        revision,
        rank_from_text(&columns.rank)?,
    )
    .with_version(version_id))
}

/// The values of a `status_retirement` row, as both engines read them.
pub(crate) struct RetirementColumns {
    pub project_id: String,
    pub status_id: String,
    pub mark_revision: i64,
    pub retired: bool,
}

pub(crate) fn retirement_from_columns(
    columns: RetirementColumns,
) -> Result<StatusRetirement, StorageError> {
    let mark = u32::try_from(columns.mark_revision).map_err(|_| {
        issue_storage_error(format!(
            "stored retirement mark {} is not valid",
            columns.mark_revision
        ))
    })?;
    let decision = if columns.retired {
        RetirementDecision::Retired
    } else {
        RetirementDecision::HasIssues
    };
    Ok(StatusRetirement::restore(
        ProjectId::new(id_from_text(&columns.project_id, "project")?),
        StatusId::new(id_from_text(&columns.status_id, "status")?),
        RetirementMark::new(mark),
        decision,
    ))
}

/// The issues of the status, as both engines count them.
pub(crate) fn count_from_column(count: i64) -> Result<u64, StorageError> {
    u64::try_from(count)
        .map_err(|_| issue_storage_error(format!("counted {count} issues in a status")))
}
