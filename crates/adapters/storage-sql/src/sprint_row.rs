//! How a sprint is rebuilt from the columns shared by both SQL dialects.

use ceiba_kernel::{Id, Timestamp};
use ceiba_planning::application::ports::StorageError;
use ceiba_planning::domain::{
    OrganizationId, ProjectId, Sprint, SprintDate, SprintGoal, SprintId, SprintName, SprintState,
};

use crate::error::planning_storage_error;

/// The values of a `sprint` row, after dialect-specific column reads.
pub(crate) struct SprintColumns {
    pub id: String,
    pub organization_id: String,
    pub project_id: String,
    pub name: String,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub state: String,
    pub revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

fn id_from_text(value: &str, what: &str) -> Result<Id, StorageError> {
    value
        .parse()
        .map_err(|_| planning_storage_error(format!("stored {what} id {value:?} is not a UUID")))
}

fn date_from_text(value: Option<String>) -> Result<Option<SprintDate>, StorageError> {
    value
        .as_deref()
        .map(SprintDate::parse)
        .transpose()
        .map_err(|error| {
            planning_storage_error(format!("stored sprint date is not valid: {error:?}"))
        })
}

pub(crate) fn sprint_from_columns(columns: SprintColumns) -> Result<Sprint, StorageError> {
    let name = SprintName::new(&columns.name).map_err(|error| {
        planning_storage_error(format!("stored sprint name is not valid: {error:?}"))
    })?;
    let goal = columns
        .goal
        .as_deref()
        .map(SprintGoal::new)
        .transpose()
        .map_err(|error| {
            planning_storage_error(format!("stored sprint goal is not valid: {error:?}"))
        })?
        .flatten();
    let state = match columns.state.as_str() {
        "planned" => SprintState::Planned,
        "active" => SprintState::Active,
        "closed" => SprintState::Closed,
        other => {
            return Err(planning_storage_error(format!(
                "stored sprint state {other:?} is not known"
            )));
        }
    };
    let revision = u64::try_from(columns.revision)
        .ok()
        .filter(|revision| *revision >= 1)
        .ok_or_else(|| planning_storage_error("stored sprint revision is not valid"))?;
    Ok(Sprint::restore(
        SprintId::new(id_from_text(&columns.id, "sprint")?),
        OrganizationId::new(id_from_text(&columns.organization_id, "organization")?),
        ProjectId::new(id_from_text(&columns.project_id, "project")?),
        name,
        goal,
        date_from_text(columns.start_date)?,
        date_from_text(columns.end_date)?,
        state,
        revision,
        columns.created_at,
        columns.updated_at,
    ))
}

/// Whether a unique violation is about the one-active-sprint index (E6-2).
/// PostgreSQL names the index; SQLite only lists its columns, so its message
/// must match exactly, or another unique index over `project_id` would pass.
pub(crate) fn is_active_sprint_conflict(error: &dyn sqlx::error::DatabaseError) -> bool {
    error.constraint() == Some("sprint_one_active_per_project")
        || error.message() == "UNIQUE constraint failed: sprint.project_id"
}
