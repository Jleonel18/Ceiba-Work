//! The issues of a project (E4-1, D43): see them and create them. Creating
//! answers with the issue as it was stored, with its key, so the interface
//! never asks for the list again.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_issues::application::{CreateIssue, CreateIssueCommand, KeyedIssue, ListIssues};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::IssuePorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct IssueResponse {
    issue_id: String,
    key: String,
    number: u32,
    #[serde(rename = "type")]
    issue_type: &'static str,
    title: String,
    description: Option<String>,
    status_id: String,
    parent_id: Option<String>,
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
            issue_type: wire::issue_type(issue.issue_type()),
            title: issue.title().as_str().to_owned(),
            description: issue.description().map(str::to_owned),
            status_id: wire::id(issue.status_id().as_id()),
            parent_id: issue.parent_id().map(|parent| wire::id(parent.as_id())),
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
    session: CurrentSession,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<IssuesResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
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
    /// Read as text so that one that is not a UUID is `parent_not_found`.
    parent_id: Option<String>,
}

/// `POST /organizations/{org}/projects/{project}/issues`.
pub(crate) async fn create<P: IssuePorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<NewIssueRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<IssueResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
    let issue_type = wire::parse_issue_type(&request.issue_type)?;
    let parent = request
        .parent_id
        .as_deref()
        .map(wire::parent_issue_id)
        .transpose()?;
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
