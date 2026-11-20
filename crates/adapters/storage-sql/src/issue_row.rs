//! How issues and the marks of retired statuses are written to and read
//! from their rows, shared by both engines (E4-1, D40, D41).

use ceiba_issues::application::ports::StorageError;
use ceiba_issues::domain::{
    AccountId, Issue, IssueId, IssueNumber, IssueTitle, IssueType, OrganizationId, ProjectId,
    Reservation, ReservationId, StatusId, StatusRetirement,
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

fn type_from_text(text: &str) -> Result<IssueType, StorageError> {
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
    pub reporter_id: String,
    pub revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub(crate) fn issue_from_columns(columns: IssueColumns) -> Result<Issue, StorageError> {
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
        AccountId::new(id_from_text(&columns.reporter_id, "reporter")?),
        columns.created_at,
        columns.updated_at,
        revision,
    ))
}

/// The values of a `status_retirement` row, as both engines read them.
pub(crate) struct RetirementColumns {
    pub project_id: String,
    pub status_id: String,
    pub reservation_id: Option<String>,
    pub reserved_until: Option<Timestamp>,
    pub stale_before: Option<Timestamp>,
    pub retired: bool,
}

pub(crate) fn retirement_from_columns(
    columns: RetirementColumns,
) -> Result<StatusRetirement, StorageError> {
    let reservation = match (columns.reservation_id, columns.reserved_until) {
        (Some(id), Some(until)) => Some(Reservation {
            id: ReservationId::new(id_from_text(&id, "reservation")?),
            until,
        }),
        (None, None) => None,
        _ => {
            return Err(issue_storage_error(
                "a stored reservation has an identifier without a lease, or a lease without one",
            ));
        }
    };
    Ok(StatusRetirement::restore(
        ProjectId::new(id_from_text(&columns.project_id, "project")?),
        StatusId::new(id_from_text(&columns.status_id, "status")?),
        reservation,
        columns.stale_before,
        columns.retired,
    ))
}
