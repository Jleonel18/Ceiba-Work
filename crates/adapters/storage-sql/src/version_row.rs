//! How a version is rebuilt from the columns shared by both SQL dialects.

use ceiba_kernel::{Id, Timestamp};
use ceiba_planning::application::ports::StorageError;
use ceiba_planning::domain::{
    OrganizationId, ProjectId, SprintDate, Version, VersionDescription, VersionId, VersionName,
    VersionState,
};

use crate::error::planning_storage_error;

/// The values of a `version` row, after dialect-specific column reads.
pub(crate) struct VersionColumns {
    pub id: String,
    pub organization_id: String,
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub state: String,
    pub revision: i64,
    pub released_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

fn id_from_text(value: &str, what: &str) -> Result<Id, StorageError> {
    value
        .parse()
        .map_err(|_| planning_storage_error(format!("stored {what} id {value:?} is not a UUID")))
}

pub(crate) fn version_from_columns(columns: VersionColumns) -> Result<Version, StorageError> {
    let invalid =
        |what: &str| planning_storage_error(format!("stored version {what} is not valid"));
    let name = VersionName::new(&columns.name).map_err(|_| invalid("name"))?;
    let description = columns
        .description
        .as_deref()
        .map(VersionDescription::new)
        .transpose()
        .map_err(|_| invalid("description"))?
        .flatten();
    let release_date = columns
        .release_date
        .as_deref()
        .map(SprintDate::parse)
        .transpose()
        .map_err(|_| invalid("date"))?;
    let state = match (columns.state.as_str(), columns.released_at) {
        ("unreleased", None) => VersionState::Unreleased,
        ("released", Some(at)) => VersionState::Released { at },
        _ => return Err(invalid("state")),
    };
    let revision = u64::try_from(columns.revision)
        .ok()
        .filter(|revision| *revision >= 1)
        .ok_or_else(|| invalid("revision"))?;
    Ok(Version::restore(
        VersionId::new(id_from_text(&columns.id, "version")?),
        OrganizationId::new(id_from_text(&columns.organization_id, "organization")?),
        ProjectId::new(id_from_text(&columns.project_id, "project")?),
        name,
        description,
        release_date,
        state,
        revision,
        columns.created_at,
        columns.updated_at,
    ))
}

/// Whether a unique violation is about the name of a version in its project
/// (E7-1). PostgreSQL names the index; SQLite only lists its columns.
pub(crate) fn is_name_conflict(error: &sqlx::Error) -> bool {
    error.as_database_error().is_some_and(|error| {
        error.is_unique_violation()
            && (error.constraint() == Some("version_name_per_project")
                || error.message()
                    == "UNIQUE constraint failed: version.project_id, version.name_key")
    })
}
