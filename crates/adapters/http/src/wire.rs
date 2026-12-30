//! How domain values are written in, and read from, the API: identifiers as
//! UUID strings, instants as RFC 3339 in UTC, enumerations as stable
//! snake_case words.

use ceiba_identity::domain::{
    OrganizationId, OrganizationRole, OwnershipTransferId, SessionStatus,
};
use ceiba_insights::domain::{
    AccountId as InsightsAccountId, OrganizationId as InsightsOrganizationId,
    ProjectId as InsightsProjectId,
};
use ceiba_issues::domain::{
    AccountId as IssueAccountId, IssueId, IssueType, OrganizationId as IssueOrganizationId,
    Priority, ProjectId as IssueProjectId,
};
use ceiba_kernel::{Id, Language, Timestamp};
use ceiba_planning::domain::{
    AccountId as PlanningAccountId, OrganizationId as PlanningOrganizationId,
    ProjectId as PlanningProjectId, SprintId, VersionId,
};
use ceiba_projects::domain::{
    AccountId as ProjectsAccountId, OrganizationId as ProjectsOrganizationId, ProjectId,
    ProjectTemplate, Role as ProjectRole,
};
use ceiba_search::domain::{
    AccountId as SearchAccountId, OrganizationId as SearchOrganizationId,
    ProjectId as SearchProjectId,
};

use ceiba_workflow::domain::{
    AccountId as WorkflowAccountId, BoardMode, OrganizationId as WorkflowOrganizationId,
    ProjectId as WorkflowProjectId, StatusCategory, StatusId,
};

use crate::error::ApiError;
use crate::error_mapping;

pub(crate) fn id(id: Id) -> String {
    id.to_string()
}

/// As the kernel writes it: `2026-11-16T15:00:00Z`.
pub(crate) fn instant(instant: Timestamp) -> String {
    instant.to_string()
}

pub(crate) fn role(role: OrganizationRole) -> &'static str {
    match role {
        OrganizationRole::Owner => "owner",
        OrganizationRole::Admin => "admin",
        OrganizationRole::Member => "member",
    }
}

/// `owner` is read too: the use case is who refuses to give it.
pub(crate) fn parse_role(text: &str) -> Result<OrganizationRole, ApiError> {
    match text {
        "owner" => Ok(OrganizationRole::Owner),
        "admin" => Ok(OrganizationRole::Admin),
        "member" => Ok(OrganizationRole::Member),
        _ => Err(error_mapping::unknown_organization_role()),
    }
}

pub(crate) fn session_status(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Active => "active",
        SessionStatus::Revoked => "revoked",
        SessionStatus::Expired => "expired",
    }
}

/// The whole seconds from `now` until `later`; none if it already passed.
pub(crate) fn seconds_until(now: Timestamp, later: Timestamp) -> u64 {
    let millis = later.as_unix_millis().saturating_sub(now.as_unix_millis());
    u64::try_from(millis / 1000).unwrap_or(0)
}

/// The organization of a path such as `/organizations/{org}/members`. Text
/// that is not a UUID is answered exactly like an organization that does
/// not exist, and that one like an organization of others: 403
/// `not_allowed` (D27), so nobody learns which organizations exist.
pub(crate) fn organization_id(text: &str) -> Result<OrganizationId, ApiError> {
    text.parse::<Id>()
        .map(OrganizationId::new)
        .map_err(|_| ApiError::not_allowed())
}

/// The same organization as [`organization_id`], for the use cases of
/// projects, which have their own identifier types (D24).
pub(crate) fn project_organization_id(text: &str) -> Result<ProjectsOrganizationId, ApiError> {
    organization_id(text).map(|organization| ProjectsOrganizationId::new(organization.as_id()))
}

/// The account behind a session, for the use cases of projects.
pub(crate) fn project_actor(account: ceiba_identity::domain::AccountId) -> ProjectsAccountId {
    ProjectsAccountId::new(account.as_id())
}

/// The same organization as [`organization_id`], for the use cases of
/// plugins.
pub(crate) fn plugins_organization_id(
    text: &str,
) -> Result<ceiba_plugins::domain::OrganizationId, ApiError> {
    organization_id(text)
        .map(|organization| ceiba_plugins::domain::OrganizationId::new(organization.as_id()))
}

/// The account behind a session, for the use cases of plugins.
pub(crate) fn plugins_actor(
    account: ceiba_identity::domain::AccountId,
) -> ceiba_plugins::domain::AccountId {
    ceiba_plugins::domain::AccountId::new(account.as_id())
}

/// The same project as [`project_id`], for the use cases of plugins.
pub(crate) fn plugins_project_id(text: &str) -> Result<ceiba_plugins::domain::ProjectId, ApiError> {
    project_id(text).map(|project| ceiba_plugins::domain::ProjectId::new(project.as_id()))
}

/// The project of a path such as `/organizations/{org}/projects/{project}`.
/// Text that is not a UUID is answered like a project that does not exist
/// (D30).
pub(crate) fn project_id(text: &str) -> Result<ProjectId, ApiError> {
    text.parse::<Id>()
        .map(ProjectId::new)
        .map_err(|_| error_mapping::project_not_found())
}

/// The account of a path such as `.../members/{account}`. Text that is not
/// a UUID is answered like an account that is not a member (D30).
pub(crate) fn member_account_id(text: &str) -> Result<ProjectsAccountId, ApiError> {
    text.parse::<Id>()
        .map(ProjectsAccountId::new)
        .map_err(|_| error_mapping::project_member_not_found())
}

pub(crate) fn project_role(role: ProjectRole) -> &'static str {
    match role {
        ProjectRole::Admin => "admin",
        ProjectRole::Member => "member",
        ProjectRole::ReadOnly => "read_only",
    }
}

/// A role as written in a body; another word is `unknown_project_role`.
pub(crate) fn parse_project_role(text: &str) -> Result<ProjectRole, ApiError> {
    match text {
        "admin" => Ok(ProjectRole::Admin),
        "member" => Ok(ProjectRole::Member),
        "read_only" => Ok(ProjectRole::ReadOnly),
        _ => Err(error_mapping::unknown_project_role()),
    }
}

pub(crate) fn project_template(template: ProjectTemplate) -> &'static str {
    match template {
        ProjectTemplate::Scrum => "scrum",
        ProjectTemplate::Kanban => "kanban",
        ProjectTemplate::BugTracking => "bugs",
    }
}

/// The language of a request (D37): `es`, `en`, or Spanish when missing.
pub(crate) fn parse_language(text: Option<&str>) -> Result<Language, ApiError> {
    text.map_or(Ok(Language::Spanish), |text| {
        text.parse().map_err(|_| error_mapping::unknown_language())
    })
}

/// A template as written in a body; another word is `template_not_available`.
pub(crate) fn parse_project_template(text: &str) -> Result<ProjectTemplate, ApiError> {
    match text {
        "scrum" => Ok(ProjectTemplate::Scrum),
        "kanban" => Ok(ProjectTemplate::Kanban),
        "bugs" => Ok(ProjectTemplate::BugTracking),
        _ => Err(error_mapping::template_not_available()),
    }
}

/// The same organization, project and actor, for the use cases of
/// workflow, which have their own identifier types (D37).
pub(crate) fn workflow_place(
    organization: &str,
    project: &str,
    actor: ceiba_identity::domain::AccountId,
) -> Result<(WorkflowAccountId, WorkflowOrganizationId, WorkflowProjectId), ApiError> {
    let organization = organization_id(organization)?;
    let project = project_id(project)?;
    Ok((
        WorkflowAccountId::new(actor.as_id()),
        WorkflowOrganizationId::new(organization.as_id()),
        WorkflowProjectId::new(project.as_id()),
    ))
}

/// The actor, the organization and the project of a path such as
/// `/organizations/{org}/projects/{project}/issues`, for the use cases of
/// issues, which have their own identifier types (D43).
pub(crate) fn issue_place(
    organization: &str,
    project: &str,
    actor: ceiba_identity::domain::AccountId,
) -> Result<(IssueAccountId, IssueOrganizationId, IssueProjectId), ApiError> {
    let organization = organization_id(organization)?;
    let project = project_id(project)?;
    Ok((
        IssueAccountId::new(actor.as_id()),
        IssueOrganizationId::new(organization.as_id()),
        IssueProjectId::new(project.as_id()),
    ))
}

/// The actor, organization and project for planning use cases (E6-1).
pub(crate) fn planning_place(
    organization: &str,
    project: &str,
    actor: ceiba_identity::domain::AccountId,
) -> Result<(PlanningAccountId, PlanningOrganizationId, PlanningProjectId), ApiError> {
    let organization = organization_id(organization)?;
    let project = project_id(project)?;
    Ok((
        PlanningAccountId::new(actor.as_id()),
        PlanningOrganizationId::new(organization.as_id()),
        PlanningProjectId::new(project.as_id()),
    ))
}

/// An invalid sprint UUID becomes an identifier that no sprint has. The
/// use case checks project permission before looking it up (D52).
pub(crate) fn sprint_id(text: &str) -> SprintId {
    SprintId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// An invalid transfer UUID becomes an identifier that no transfer has, as
/// [`sprint_id`] (E18-5).
pub(crate) fn ownership_transfer_id(text: &str) -> OwnershipTransferId {
    OwnershipTransferId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// An invalid version UUID becomes an identifier that no version has, as
/// [`sprint_id`] (D84).
pub(crate) fn version_id(text: &str) -> VersionId {
    VersionId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// An invalid neighboring issue UUID becomes an identifier that no issue
/// has. The use case checks project permission before looking it up (D54).
pub(crate) fn issue_neighbour_id(text: &str) -> IssueId {
    IssueId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// The type of an issue as the API writes it (D43).
pub(crate) fn issue_type(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "epic",
        IssueType::Story => "story",
        IssueType::Task => "task",
        IssueType::Bug => "bug",
        IssueType::Subtask => "subtask",
    }
}

/// A type as written in a body; another word is `unknown_issue_type`.
pub(crate) fn parse_issue_type(text: &str) -> Result<IssueType, ApiError> {
    match text {
        "epic" => Ok(IssueType::Epic),
        "story" => Ok(IssueType::Story),
        "task" => Ok(IssueType::Task),
        "bug" => Ok(IssueType::Bug),
        "subtask" => Ok(IssueType::Subtask),
        _ => Err(error_mapping::unknown_issue_type()),
    }
}

/// The identifier of an issue of a path such as `.../issues/{issue}`. Text
/// that is not a UUID is answered like an issue the project does not have
/// (E4-2).
pub(crate) fn issue_id(text: &str) -> Result<IssueId, ApiError> {
    text.parse::<Id>()
        .map(IssueId::new)
        .map_err(|_| crate::error_mapping::issue_not_found())
}

/// An account in a body, such as the assignee of an issue (E4-2). Text
/// that is not a UUID becomes the nil UUID, which no account has: the use
/// case answers it like an account that may not write in the project.
pub(crate) fn issue_account_id(text: &str) -> IssueAccountId {
    IssueAccountId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// The priority of an issue as the API writes it (E4-2).
pub(crate) fn priority(priority: Priority) -> &'static str {
    priority.as_str()
}

/// A priority as written in a body; another word is `unknown_priority`.
pub(crate) fn parse_priority(text: &str) -> Result<Priority, ApiError> {
    Priority::parse(text).ok_or_else(crate::error_mapping::unknown_priority)
}

/// The parent of a new issue. Text that is not a UUID becomes the nil UUID,
/// which no issue has (identifiers are UUID v7): the use case answers it
/// like a parent that does not exist, after the permission and the workflow
/// (D40, D43), so whoever is not a member learns nothing from it.
pub(crate) fn parent_issue_id(text: &str) -> IssueId {
    IssueId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// An issue that blocks another, in the body of an edit (E4-9, D78). Text
/// that is not a UUID becomes the nil UUID, which no issue has: the use case
/// answers it after the permission, like an issue of another project.
pub(crate) fn blocking_issue_id(text: &str) -> IssueId {
    IssueId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// The version in the body of an edit of an issue (E7-1, D84), as
/// [`issue_sprint_id`].
pub(crate) fn issue_version_id(text: &str) -> ceiba_issues::domain::VersionId {
    ceiba_issues::domain::VersionId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// The sprint in the body of an edit of an issue (E6-2, D55), or the one a
/// neighbour is seen in when ordering (D100). Text that is
/// not a UUID becomes the nil UUID, which no sprint has: the use case answers
/// it after the permission, like a sprint of another project.
pub(crate) fn issue_sprint_id(text: &str) -> ceiba_issues::domain::SprintId {
    ceiba_issues::domain::SprintId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// A status in the body of a move of an issue (D47). Text that is not a UUID
/// becomes the nil UUID, which no status has: the use case answers it after
/// the permission, like a status the workflow does not have.
pub(crate) fn issue_status_id(text: &str) -> ceiba_issues::domain::StatusId {
    ceiba_issues::domain::StatusId::new(text.parse::<Id>().unwrap_or(Id::NIL))
}

/// The status of a path such as `.../workflow/statuses/{status}`, or of a
/// body. Text that is not a UUID is answered like a status the workflow
/// does not have.
pub(crate) fn status_id(text: &str) -> Result<StatusId, ApiError> {
    text.parse::<Id>()
        .map(StatusId::new)
        .map_err(|_| error_mapping::status_not_found())
}

pub(crate) fn status_category(category: StatusCategory) -> &'static str {
    match category {
        StatusCategory::ToDo => "to_do",
        StatusCategory::InProgress => "in_progress",
        StatusCategory::Done => "done",
    }
}

/// A mode of the board as written in a body; another word is
/// `unknown_board_mode`.
pub(crate) fn parse_board_mode(mode: &str) -> Result<BoardMode, ApiError> {
    match mode {
        "sprint" => Ok(BoardMode::Sprint),
        "kanban" => Ok(BoardMode::Kanban),
        _ => Err(error_mapping::unknown_board_mode()),
    }
}

/// A group as written in a body; another word is `unknown_status_category`.
pub(crate) fn parse_status_category(text: &str) -> Result<StatusCategory, ApiError> {
    match text {
        "to_do" => Ok(StatusCategory::ToDo),
        "in_progress" => Ok(StatusCategory::InProgress),
        "done" => Ok(StatusCategory::Done),
        _ => Err(error_mapping::unknown_status_category()),
    }
}

pub(crate) fn board_mode(mode: BoardMode) -> &'static str {
    match mode {
        BoardMode::Sprint => "sprint",
        BoardMode::Kanban => "kanban",
    }
}

/// The same organization, project and actor, for the use cases of insights
/// (E10-2).
pub(crate) fn insights_place(
    organization: &str,
    project: &str,
    actor: ceiba_identity::domain::AccountId,
) -> Result<(InsightsAccountId, InsightsOrganizationId, InsightsProjectId), ApiError> {
    let organization = organization_id(organization)?;
    let project = project_id(project)?;
    Ok((
        InsightsAccountId::new(actor.as_id()),
        InsightsOrganizationId::new(organization.as_id()),
        InsightsProjectId::new(project.as_id()),
    ))
}

/// The same organization, project and actor, for the use cases of search
/// (E8-1, E8-2).
pub(crate) fn search_place(
    organization: &str,
    project: &str,
    actor: ceiba_identity::domain::AccountId,
) -> Result<(SearchAccountId, SearchOrganizationId, SearchProjectId), ApiError> {
    let organization = organization_id(organization)?;
    let project = project_id(project)?;
    Ok((
        SearchAccountId::new(actor.as_id()),
        SearchOrganizationId::new(organization.as_id()),
        SearchProjectId::new(project.as_id()),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn counts_whole_seconds_and_never_below_zero() {
        let now = Timestamp::parse_rfc3339("2026-11-16T15:00:00Z").unwrap();
        let later = Timestamp::parse_rfc3339("2026-12-16T15:00:00.999Z").unwrap();
        assert_eq!(seconds_until(now, later), 30 * 24 * 60 * 60);
        assert_eq!(seconds_until(later, now), 0);
    }

    #[test]
    fn an_organization_that_is_not_a_uuid_is_not_allowed() {
        let error = organization_id("not-a-uuid").unwrap_err();
        assert_eq!(
            format!("{error:?}"),
            format!("{:?}", ApiError::not_allowed())
        );
        assert!(organization_id("0196f9a2-7c1e-7d3a-9b2f-4c5d6e7f8a9b").is_ok());
    }

    #[test]
    fn project_words_round_trip_and_unknown_ones_are_refused() {
        for role in ["admin", "member", "read_only"] {
            assert_eq!(project_role(parse_project_role(role).unwrap()), role);
        }
        assert!(parse_project_role("owner").is_err());
        for text in ["owner", "admin", "member"] {
            assert_eq!(role(parse_role(text).unwrap()), text);
        }
        assert!(parse_role("Admin").is_err());
        assert!(parse_project_role("Admin").is_err());
        for template in ["scrum", "kanban", "bugs"] {
            assert_eq!(
                project_template(parse_project_template(template).unwrap()),
                template
            );
        }
        assert!(parse_project_template("Kanban").is_err());
    }
}
