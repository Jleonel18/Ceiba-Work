//! How workflows and their statuses are written to and read from rows,
//! shared by both engines.

use ceiba_kernel::{Id, Timestamp};
use ceiba_workflow::application::ports::StorageError;
use ceiba_workflow::domain::{
    BoardMode, ColumnName, ColumnRun, OrganizationId, ProjectId, RetirementMark, Status,
    StatusCategory, StatusId, StatusName, WipLimit, Workflow, WorkflowTemplate,
};

use crate::error::workflow_storage_error;

pub(crate) fn category_to_text(category: StatusCategory) -> &'static str {
    match category {
        StatusCategory::ToDo => "to_do",
        StatusCategory::InProgress => "in_progress",
        StatusCategory::Done => "done",
    }
}

fn category_from_text(text: &str) -> Result<StatusCategory, StorageError> {
    match text {
        "to_do" => Ok(StatusCategory::ToDo),
        "in_progress" => Ok(StatusCategory::InProgress),
        "done" => Ok(StatusCategory::Done),
        other => Err(workflow_storage_error(format!(
            "unknown status category {other:?}"
        ))),
    }
}

pub(crate) fn board_mode_to_text(mode: BoardMode) -> &'static str {
    match mode {
        BoardMode::Sprint => "sprint",
        BoardMode::Kanban => "kanban",
    }
}

fn board_mode_from_text(text: &str) -> Result<BoardMode, StorageError> {
    match text {
        "sprint" => Ok(BoardMode::Sprint),
        "kanban" => Ok(BoardMode::Kanban),
        other => Err(workflow_storage_error(format!(
            "unknown board mode {other:?}"
        ))),
    }
}

pub(crate) fn workflow_template_to_text(template: WorkflowTemplate) -> &'static str {
    match template {
        WorkflowTemplate::Scrum => "scrum",
        WorkflowTemplate::Kanban => "kanban",
        WorkflowTemplate::BugTracking => "bugs",
    }
}

fn id_from_text(id: &str, what: &str) -> Result<Id, StorageError> {
    id.parse()
        .map_err(|_| workflow_storage_error(format!("stored {what} id {id:?} is not a UUID")))
}

/// The values of a `workflow` row, as both engines read them.
pub(crate) struct WorkflowColumns<'a> {
    pub project_id: &'a str,
    pub organization_id: &'a str,
    pub default_done: &'a str,
    pub board_mode: &'a str,
    /// How many `board_column` rows the project has.
    pub column_count: i64,
    pub revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The values of a `status` row, as both engines read them.
pub(crate) struct StatusColumns {
    pub id: String,
    pub name: String,
    pub category: String,
    /// The mark of its removal, while it is being removed (D42).
    pub retiring_since: Option<i64>,
    /// The position of its column of the board.
    pub board_column: i64,
    /// The `board_column` row of that position, if there is one.
    pub column_position: Option<i64>,
    pub column_name: Option<String>,
    pub column_wip_limit: Option<i64>,
}

/// The columns of the board, from the column of each status in order: the
/// positions go from 0 with no gaps, and each one has its row.
fn column_runs(
    statuses: &[StatusColumns],
    column_count: i64,
) -> Result<Vec<ColumnRun>, StorageError> {
    let mut runs: Vec<ColumnRun> = Vec::new();
    for status in statuses {
        let next = i64::try_from(runs.len()).unwrap_or(i64::MAX);
        if status.column_position != Some(status.board_column) {
            return Err(broken_columns());
        }
        match runs.last_mut() {
            Some(run) if status.board_column == next - 1 => run.len += 1,
            _ if status.board_column == next => {
                let name = status
                    .column_name
                    .as_deref()
                    .map(ColumnName::new)
                    .transpose()
                    .map_err(|_| broken_columns())?;
                let wip_limit = status
                    .column_wip_limit
                    .map(wip_limit_from_stored)
                    .transpose()?;
                runs.push(ColumnRun {
                    len: 1,
                    name,
                    wip_limit,
                });
            }
            _ => return Err(broken_columns()),
        }
    }
    if i64::try_from(runs.len()).ok() != Some(column_count) {
        return Err(broken_columns());
    }
    Ok(runs)
}

fn wip_limit_from_stored(limit: i64) -> Result<WipLimit, StorageError> {
    u32::try_from(limit)
        .ok()
        .and_then(|limit| WipLimit::new(limit).ok())
        .ok_or_else(|| workflow_storage_error(format!("stored column limit {limit} is not valid")))
}

fn broken_columns() -> StorageError {
    workflow_storage_error("stored board columns do not match the statuses")
}

/// Rebuilds a workflow from its row and the rows of its statuses, already
/// sorted by position.
pub(crate) fn workflow_from_columns(
    columns: WorkflowColumns<'_>,
    statuses: Vec<StatusColumns>,
) -> Result<Workflow, StorageError> {
    let runs = column_runs(&statuses, columns.column_count)?;
    let statuses = statuses
        .into_iter()
        .map(|status| {
            let retiring = status
                .retiring_since
                .map(|revision| {
                    u32::try_from(revision)
                        .map(RetirementMark::new)
                        .map_err(|_| {
                            workflow_storage_error(format!(
                                "stored retirement mark {revision} is not valid"
                            ))
                        })
                })
                .transpose()?;
            Ok(Status::restore(
                StatusId::new(id_from_text(&status.id, "status")?),
                StatusName::new(&status.name).map_err(|violation| {
                    workflow_storage_error(format!(
                        "stored status name {:?} is not valid: {violation:?}",
                        status.name
                    ))
                })?,
                category_from_text(&status.category)?,
                retiring,
            ))
        })
        .collect::<Result<Vec<_>, StorageError>>()?;
    let revision = u32::try_from(columns.revision)
        .ok()
        .filter(|revision| *revision >= 1)
        .ok_or_else(|| {
            workflow_storage_error(format!(
                "stored workflow revision {} is not valid",
                columns.revision
            ))
        })?;
    Workflow::restore(
        ProjectId::new(id_from_text(columns.project_id, "project")?),
        OrganizationId::new(id_from_text(columns.organization_id, "organization")?),
        statuses,
        runs,
        StatusId::new(id_from_text(columns.default_done, "status")?),
        board_mode_from_text(columns.board_mode)?,
        revision,
        columns.created_at,
        columns.updated_at,
    )
    .map_err(|_| broken_columns())
}

/// The position of each status, its index in the workflow, and the one of
/// its column.
pub(crate) fn positioned(workflow: &Workflow) -> impl Iterator<Item = (i64, i64, &Status)> {
    let columns = workflow
        .column_runs()
        .iter()
        .enumerate()
        .flat_map(|(index, run)| std::iter::repeat_n(position(index), run.len));
    workflow
        .statuses()
        .iter()
        .zip(columns)
        .enumerate()
        .map(|(index, (status, column))| (position(index), column, status))
}

/// The position of each column of the board, with its own name and its limit.
pub(crate) fn positioned_columns(
    workflow: &Workflow,
) -> impl Iterator<Item = (i64, Option<&str>, Option<i64>)> {
    workflow
        .column_runs()
        .iter()
        .enumerate()
        .map(|(index, run)| {
            (
                position(index),
                run.name.as_ref().map(ColumnName::as_str),
                run.wip_limit.map(|limit| i64::from(limit.get())),
            )
        })
}

fn position(index: usize) -> i64 {
    i64::try_from(index).unwrap_or(i64::MAX)
}
