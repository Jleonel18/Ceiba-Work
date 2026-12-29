//! The issues of a project (E4-1, E4-2, E4-3, E4-8, D43): see them, create
//! them, edit their fields, move them to another status and delete them. Creating and editing answer with the issue as it was
//! stored, with its key, so the interface never asks for the list again.

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::{HeaderName, StatusCode};
use ceiba_issues::application::{
    CreateIssue, CreateIssueCommand, DeleteIssue, EditIssue, EditIssueCommand, KeyedIssue,
    ListIssues, RankIssue, RankIssueCommand, SprintChoice, TransitionIssue, TransitionIssueCommand,
    VersionChoice,
};
use ceiba_issues::domain::Placement;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams, present};
use crate::ports::IssuePorts;
use crate::routes::attachments::parameter;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct IssueResponse {
    issue_id: String,
    key: String,
    number: u32,
    rank: String,
    #[serde(rename = "type")]
    issue_type: &'static str,
    title: String,
    description: Option<String>,
    status_id: String,
    parent_id: Option<String>,
    assignee_id: Option<String>,
    priority: Option<&'static str>,
    points: Option<u32>,
    labels: Vec<String>,
    start_date: Option<String>,
    due_date: Option<String>,
    /// The sprint of a story, a task or a bug (E6-2, D55); a subtask is
    /// where its parent is.
    sprint_id: Option<String>,
    /// The version it is delivered in (E7-1, D84).
    version_id: Option<String>,
    /// The issues of the project that must be done before it (E4-9, D78).
    blocked_by: Vec<String>,
    reporter_id: String,
    revision: u64,
    created_at: String,
    updated_at: String,
}

impl From<&KeyedIssue> for IssueResponse {
    fn from(keyed: &KeyedIssue) -> Self {
        let issue = &keyed.issue;
        Self {
            issue_id: wire::id(issue.id().as_id()),
            key: keyed.key.to_string(),
            number: issue.number().get(),
            rank: issue.rank().as_str().to_owned(),
            issue_type: wire::issue_type(issue.issue_type()),
            title: issue.title().as_str().to_owned(),
            description: issue.description().map(str::to_owned),
            status_id: wire::id(issue.status_id().as_id()),
            parent_id: issue.parent_id().map(|parent| wire::id(parent.as_id())),
            assignee_id: issue.assignee_id().map(|account| wire::id(account.as_id())),
            priority: issue.priority().map(wire::priority),
            points: issue.points().map(|points| points.get()),
            labels: issue
                .labels()
                .iter()
                .map(|label| label.to_string())
                .collect(),
            start_date: issue.start_date().map(|date| date.to_string()),
            due_date: issue.due_date().map(|date| date.to_string()),
            sprint_id: issue.sprint_id().map(|sprint| wire::id(sprint.as_id())),
            version_id: issue.version_id().map(|version| wire::id(version.as_id())),
            blocked_by: issue
                .blockers()
                .iter()
                .map(|blocker| wire::id(blocker.as_id()))
                .collect(),
            reporter_id: wire::id(issue.reporter_id().as_id()),
            revision: issue.revision(),
            created_at: wire::instant(issue.created_at()),
            updated_at: wire::instant(issue.updated_at()),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct IssuesResponse {
    issues: Vec<IssueResponse>,
}

/// `GET /organizations/{org}/projects/{project}/issues`.
pub(crate) async fn list<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<IssuesResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let issues = ListIssues::new(ports.issues(), ports.issue_access())
        .execute(actor, organization, project)
        .await?;
    Ok((
        [session::no_store()],
        Json(IssuesResponse {
            issues: issues.iter().map(IssueResponse::from).collect(),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct NewIssueRequest {
    /// Read as text so that an unknown type is `unknown_issue_type` (422),
    /// not a malformed body.
    #[serde(rename = "type")]
    issue_type: String,
    title: String,
    /// Markdown, as it was written: `""` is kept apart from no description.
    description: Option<String>,
    /// Read as text so that one that is not a UUID is `parent_not_found`,
    /// after the permission (D43).
    parent_id: Option<String>,
}

/// `POST /organizations/{org}/projects/{project}/issues`.
pub(crate) async fn create<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<NewIssueRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<IssueResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue_type = wire::parse_issue_type(&request.issue_type)?;
    let parent = request.parent_id.as_deref().map(wire::parent_issue_id);
    let ports = &*state.ports;
    let created = CreateIssue::new(
        ports.issues(),
        ports.issue_access(),
        ports.initial_status(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        CreateIssueCommand {
            issue_type,
            title: request.title,
            description: request.description,
            parent,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(IssueResponse::from(&created)),
    ))
}

/// The fields of an issue, as an edit sends them (E4-2): all of them, with
/// the revision the edit was made from.
#[derive(Deserialize)]
pub(crate) struct EditIssueRequest {
    /// The revision the interface read: if the issue changed since, the
    /// edit is refused with `changed_meanwhile`.
    revision: u64,
    title: String,
    description: Option<String>,
    /// Read as text so that one that is not a UUID is `parent_not_found`.
    parent_id: Option<String>,
    /// Read as text so that one that is not a UUID is
    /// `assignee_not_allowed`.
    assignee_id: Option<String>,
    /// Read as text so that an unknown word is `unknown_priority`.
    priority: Option<String>,
    points: Option<u32>,
    /// Missing labels are no labels.
    #[serde(default)]
    labels: Vec<String>,
    /// `YYYY-MM-DD`; anything else is `invalid_date`.
    start_date: Option<String>,
    due_date: Option<String>,
    /// The sprint (E6-2, D55): `null` is the backlog, and a body without
    /// the field keeps the sprint the issue has, so a client that does not
    /// know it (an older interface still open) never moves the issue by
    /// omission. Read as text so that one that is not a UUID is
    /// `sprint_not_found`.
    #[serde(default, deserialize_with = "present")]
    sprint_id: Option<Option<String>>,
    /// The version (E7-1, D84), as the sprint: `null` is none, and a body
    /// without the field keeps the one the issue has.
    #[serde(default, deserialize_with = "present")]
    version_id: Option<Option<String>>,
    /// The issues that must be done before it (E4-9, D78): all of them. A
    /// body without the field, or with `null`, keeps the ones the issue
    /// has. Read as text so that one that is not a UUID is
    /// `blocker_not_found`.
    blocked_by: Option<Vec<String>>,
}

/// `PUT /organizations/{org}/projects/{project}/issues/{issue}` (E4-2):
/// sets every field of the issue and answers it as it was stored.
pub(crate) async fn edit<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<EditIssueRequest>,
) -> Result<([(HeaderName, String); 1], Json<IssueResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let priority = request
        .priority
        .as_deref()
        .map(wire::parse_priority)
        .transpose()?;
    let assignee = request.assignee_id.as_deref().map(wire::issue_account_id);
    let ports = &*state.ports;
    let edited = EditIssue::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_sprints(),
        ports.issue_versions(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        EditIssueCommand {
            issue,
            expected_revision: request.revision,
            title: request.title,
            description: request.description,
            parent: request.parent_id.as_deref().map(wire::parent_issue_id),
            assignee,
            priority,
            points: request.points,
            labels: request.labels,
            start_date: request.start_date,
            due_date: request.due_date,
            sprint: match request.sprint_id {
                None => SprintChoice::Keep,
                Some(sprint) => SprintChoice::of(sprint.as_deref().map(wire::issue_sprint_id)),
            },
            version: match request.version_id {
                None => VersionChoice::Keep,
                Some(version) => VersionChoice::of(version.as_deref().map(wire::issue_version_id)),
            },
            blocked_by: request.blocked_by.map(|blockers| {
                blockers
                    .iter()
                    .map(|blocker| wire::blocking_issue_id(blocker))
                    .collect()
            }),
        },
    )
    .await?;
    Ok(([session::no_store()], Json(IssueResponse::from(&edited))))
}

/// A move of an issue (E4-3, D47): the status it leaves, as the interface
/// showed it, and the one it goes to.
#[derive(Deserialize)]
pub(crate) struct TransitionIssueRequest {
    /// Read as text so that one that is not a UUID is answered after the
    /// permission: as a status the issue is not in, `changed_meanwhile`.
    from: String,
    /// Read as text so that one that is not a UUID is `status_not_found`,
    /// after the permission.
    to: String,
    /// An optional neighboring issue placed before or after this issue.
    after: Option<String>,
    before: Option<String>,
    /// The status in which the client sees the neighbour, `to` if missing
    /// (D98). Read as text so that one that is not a UUID is answered like a
    /// neighbour that is not one.
    neighbour_status: Option<String>,
}

/// `PUT /organizations/{org}/projects/{project}/issues/{issue}/status`
/// (E4-3): moves the issue and answers it as it was stored.
pub(crate) async fn transition<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<TransitionIssueRequest>,
) -> Result<([(HeaderName, String); 1], Json<IssueResponse>), ApiError> {
    let placement = match (request.after.as_deref(), request.before.as_deref()) {
        (Some(_), Some(_)) => return Err(ApiError::malformed_request()),
        (Some(after), None) => Placement::After(wire::issue_neighbour_id(after)),
        (None, Some(before)) => Placement::Before(wire::issue_neighbour_id(before)),
        // A status of a neighbour that is not given.
        (None, None) if request.neighbour_status.is_some() => {
            return Err(ApiError::malformed_request());
        }
        (None, None) => Placement::Keep,
    };
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    let moved = TransitionIssue::new(
        ports.issues(),
        ports.issue_access(),
        ports.workflow_status(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        TransitionIssueCommand {
            issue,
            from: wire::issue_status_id(&request.from),
            to: wire::issue_status_id(&request.to),
            placement,
            neighbour_status: request
                .neighbour_status
                .as_deref()
                .map(wire::issue_status_id),
        },
    )
    .await?;
    Ok(([session::no_store()], Json(IssueResponse::from(&moved))))
}

/// An order of an issue in the backlog view (E6-4, D57): exactly one
/// neighbour, the issue above it in its section (`after`) or the one below
/// it, when it falls at the top (`before`).
#[derive(Deserialize)]
pub(crate) struct RankIssueRequest {
    /// Read as text so that one that is not a UUID is answered after the
    /// permission: as a neighbour that is not there, `changed_meanwhile`.
    after: Option<String>,
    before: Option<String>,
    /// The sprint in which the client sees the neighbour, `null` for none;
    /// if missing, the one of the issue (E5-3, D100). Read as text so that
    /// one that is not a UUID is answered like a neighbour that is not one.
    #[serde(default, deserialize_with = "present")]
    neighbour_sprint: Option<Option<String>>,
}

/// `PUT /organizations/{org}/projects/{project}/issues/{issue}/rank`
/// (E6-4, D57): orders the issue next to another of its sprint, of the
/// backlog, or of the sprint the client names (E5-3), and answers it as it
/// was stored. Its status and revision do not change.
pub(crate) async fn rank<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<RankIssueRequest>,
) -> Result<([(HeaderName, String); 1], Json<IssueResponse>), ApiError> {
    let placement = match (request.after.as_deref(), request.before.as_deref()) {
        (Some(after), None) => Placement::After(wire::issue_neighbour_id(after)),
        (None, Some(before)) => Placement::Before(wire::issue_neighbour_id(before)),
        // Exactly one neighbour (D57).
        (Some(_), Some(_)) | (None, None) => return Err(ApiError::malformed_request()),
    };
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    let ranked = RankIssue::new(
        ports.issues(),
        ports.issue_access(),
        ports.workflow_status(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        RankIssueCommand {
            issue,
            placement,
            neighbour_sprint: request
                .neighbour_sprint
                .map(|sprint| sprint.as_deref().map(wire::issue_sprint_id)),
        },
    )
    .await?;
    Ok(([session::no_store()], Json(IssueResponse::from(&ranked))))
}

/// `DELETE /organizations/{org}/projects/{project}/issues/{issue}` (E4-8,
/// D48): deletes the issue and answers 204 without a body. With
/// `?subtasks=N`, its subtasks too, if they are not more than `N` and the
/// rules of the project allow it (E2-6, D86).
pub(crate) async fn delete<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
    RawQuery(query): RawQuery,
) -> Result<(StatusCode, [(HeaderName, String); 1]), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let subtasks = match parameter(query.as_deref(), "subtasks") {
        Some(count) => count.parse().map_err(|_| ApiError::malformed_request())?,
        None => 0,
    };
    let ports = &*state.ports;
    DeleteIssue::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_rules(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(actor, organization, project, issue, subtasks)
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}
