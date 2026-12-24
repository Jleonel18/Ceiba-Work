//! How workflows and their statuses are written to and read from rows,
//! shared by both engines.

use ceiba_kernel::{Id, Timestamp};
use ceiba_workflow::application::ports::StorageError;
use ceiba_workflow::domain::{
    BoardMode, OrganizationId, ProjectId, RetirementMark, Status, StatusCategory, StatusId,
    StatusName, Workflow, WorkflowTemplate,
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
    }
}

fn board_mode_from_text(text: &str) -> Result<BoardMode, StorageError> {
    match text {
        "sprint" => Ok(BoardMode::Sprint),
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
}

/// Rebuilds a workflow from its row and the rows of its statuses, already
/// sorted by position.
pub(crate) fn workflow_from_columns(
    columns: WorkflowColumns<'_>,
    statuses: Vec<StatusColumns>,
) -> Result<Workflow, StorageError> {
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
    Ok(Workflow::restore(
        ProjectId::new(id_from_text(columns.project_id, "project")?),
        OrganizationId::new(id_from_text(columns.organization_id, "organization")?),
        statuses,
        StatusId::new(id_from_text(columns.default_done, "status")?),
        board_mode_from_text(columns.board_mode)?,
        revision,
        columns.created_at,
        columns.updated_at,
    ))
}

/// The position of each status: its index in the workflow.
pub(crate) fn positioned(workflow: &Workflow) -> impl Iterator<Item = (i64, &Status)> {
    workflow
        .statuses()
        .iter()
        .enumerate()
        .map(|(index, status)| (i64::try_from(index).unwrap_or(i64::MAX), status))
}
