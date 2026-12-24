//! How projects and their memberships are written to and read from rows,
//! shared by both engines.

use ceiba_kernel::{Id, Timestamp};
use ceiba_projects::application::ports::StorageError;
use ceiba_projects::domain::{
    AccountId, Membership, MembershipChange, OrganizationId, OrganizationStanding, Project,
    ProjectCode, ProjectDescription, ProjectId, ProjectKey, ProjectName, ProjectRules,
    ProjectTemplate, Role,
};

use crate::error::project_storage_error;

pub(crate) fn template_to_text(template: ProjectTemplate) -> &'static str {
    match template {
        ProjectTemplate::Scrum => "scrum",
        ProjectTemplate::Kanban => "kanban",
        ProjectTemplate::BugTracking => "bugs",
    }
}

pub(crate) fn template_from_text(text: &str) -> Result<ProjectTemplate, StorageError> {
    match text {
        "scrum" => Ok(ProjectTemplate::Scrum),
        "kanban" => Ok(ProjectTemplate::Kanban),
        "bugs" => Ok(ProjectTemplate::BugTracking),
        other => Err(project_storage_error(format!(
            "unknown project template {other:?}"
        ))),
    }
}

pub(crate) fn role_to_text(role: Role) -> &'static str {
    match role {
        Role::Admin => "admin",
        Role::Member => "member",
        Role::ReadOnly => "read_only",
    }
}

pub(crate) fn role_from_text(text: &str) -> Result<Role, StorageError> {
    match text {
        "admin" => Ok(Role::Admin),
        "member" => Ok(Role::Member),
        "read_only" => Ok(Role::ReadOnly),
        other => Err(project_storage_error(format!(
            "unknown project role {other:?}"
        ))),
    }
}

fn id_from_text(id: &str, what: &str) -> Result<Id, StorageError> {
    id.parse()
        .map_err(|_| project_storage_error(format!("stored {what} id {id:?} is not a UUID")))
}

fn positive_from_column(value: i64, what: &str) -> Result<u32, StorageError> {
    u32::try_from(value)
        .ok()
        .filter(|value| *value >= 1)
        .ok_or_else(|| project_storage_error(format!("stored {what} {value} is not valid")))
}

/// The values of a `project` row, as both engines read them.
pub(crate) struct ProjectColumns<'a> {
    pub id: &'a str,
    pub organization_id: &'a str,
    pub key: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub template: &'a str,
    pub rules: ProjectRules,
    pub code: &'a str,
    pub revision: i64,
    pub members_revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Rebuilds a project from the values of its row. Stored data that the
/// domain would not accept is reported as a storage error, never ignored.
pub(crate) fn project_from_columns(columns: ProjectColumns<'_>) -> Result<Project, StorageError> {
    let key = ProjectKey::new(columns.key).map_err(|_| {
        project_storage_error(format!("stored project key {:?} is not valid", columns.key))
    })?;
    // A valid key is stored exactly as the domain writes it.
    if key.as_str() != columns.key {
        return Err(project_storage_error(format!(
            "stored project key {:?} is not valid",
            columns.key
        )));
    }
    let name = ProjectName::new(columns.name).map_err(|_| {
        project_storage_error(format!(
            "stored project name {:?} is not valid",
            columns.name
        ))
    })?;
    let description = columns
        .description
        .map(ProjectDescription::new)
        .transpose()
        .map_err(|_| project_storage_error("stored project description is not valid"))?
        .flatten();
    // A valid code is stored exactly as the domain keeps it (E3-5).
    let code = ProjectCode::parse(columns.code)
        .ok()
        .filter(|code| code.symbols() == columns.code)
        .ok_or_else(|| project_storage_error("stored project code is not valid"))?;
    Ok(Project::restore(
        ProjectId::new(id_from_text(columns.id, "project")?),
        OrganizationId::new(id_from_text(columns.organization_id, "organization")?),
        key,
        name,
        description,
        template_from_text(columns.template)?,
        columns.rules,
        code,
        positive_from_column(columns.revision, "revision")?,
        positive_from_column(columns.members_revision, "members revision")?,
        columns.created_at,
        columns.updated_at,
    ))
}

/// Rebuilds a membership from the values of its row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn membership_from_columns(
    project_id: &str,
    account_id: &str,
    role: &str,
    admission: i64,
    revision: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
) -> Result<Membership, StorageError> {
    Ok(Membership::restore(
        ProjectId::new(id_from_text(project_id, "project")?),
        AccountId::new(id_from_text(account_id, "account")?),
        role_from_text(role)?,
        admission_from_column(admission)?,
        positive_from_column(revision, "revision")?,
        created_at,
        updated_at,
    ))
}

/// The membership saved with a new project must be of that project:
/// anything else is a mistake of the caller, reported before touching the
/// database.
pub(crate) fn check_membership_of(
    project: &Project,
    membership: &Membership,
) -> Result<(), StorageError> {
    if membership.project_id() != project.id() {
        return Err(project_storage_error(
            "the membership belongs to another project",
        ));
    }
    Ok(())
}

/// The membership a project is saved with is its creator's: of that project
/// and its admin, since a project is never born without one (E3-3).
/// Anything else is a mistake of the caller, reported before touching the
/// database.
pub(crate) fn check_creator_of(project: &Project, admin: &Membership) -> Result<(), StorageError> {
    check_membership_of(project, admin)?;
    if admin.role() != Role::Admin {
        return Err(project_storage_error(
            "the creator of a project must be its admin",
        ));
    }
    Ok(())
}

/// The memberships changed with the members of a project must be of that
/// project: anything else is a mistake of the caller, reported before
/// touching the database.
pub(crate) fn check_changes_of(
    project: &Project,
    changes: &[MembershipChange],
) -> Result<(), StorageError> {
    if changes
        .iter()
        .any(|change| change.membership().project_id() != project.id())
    {
        return Err(project_storage_error(
            "a membership belongs to another project",
        ));
    }
    Ok(())
}

/// Rebuilds this module's copy of whether an account may work in an
/// organization from the values of its row.
pub(crate) fn standing_from_columns(
    organization_id: &str,
    account_id: &str,
    may_work: bool,
    version: i64,
    admission: i64,
) -> Result<OrganizationStanding, StorageError> {
    let version = u32::try_from(version).map_err(|_| {
        project_storage_error(format!("stored standing version {version} is not valid"))
    })?;
    Ok(OrganizationStanding::new(
        OrganizationId::new(id_from_text(organization_id, "organization")?),
        AccountId::new(id_from_text(account_id, "account")?),
        may_work,
        version,
        admission_from_column(admission)?,
    ))
}

/// An admission as stored: 0 for a membership whose account had no
/// admission in the organization when it was filled in.
fn admission_from_column(admission: i64) -> Result<u32, StorageError> {
    u32::try_from(admission)
        .map_err(|_| project_storage_error(format!("stored admission {admission} is not valid")))
}

/// Whether a unique violation is about the code of a project (E3-5): the
/// `project_code` index in PostgreSQL, the `project.code` column in SQLite.
pub(crate) fn is_code_conflict(error: &dyn sqlx::error::DatabaseError) -> bool {
    error.constraint() == Some("project_code") || error.message().contains("project.code")
}

/// Whether a unique violation is about the key of a project in its
/// organization (D24): the `UNIQUE (organization_id, key)` of the `project`
/// table, named `project_organization_id_key_key` by PostgreSQL.
pub(crate) fn is_key_conflict(error: &dyn sqlx::error::DatabaseError) -> bool {
    error.constraint() == Some("project_organization_id_key_key")
        || error
            .message()
            .contains("project.organization_id, project.key")
}
