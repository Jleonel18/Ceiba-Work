//! Changing and deleting many issues at once (E8-4). Each issue that is
//! refused answers with the code it would have on its own.

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use axum::http::HeaderName;
use ceiba_issues::application::{
    BulkFailure, BulkOutcome, ChangeIssues, ChangeIssuesCommand, Choice, DeleteIssues,
    IssuesChange, MAX_BULK_ISSUES, SprintChoice, VersionChoice,
};
use ceiba_issues::domain::IssueId;
use ceiba_kernel::{Id, IdGenerator};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams, present};
use crate::ports::IssuePorts;
use crate::routes::issues::IssueResponse;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::throttle;
use crate::wire;

/// How many issues one write of the account's budget pays for (D51, D88).
const ISSUES_PER_WRITE: usize = 10;

/// Spends the writes of `count` issues, except the one [`Actor`] already
/// spent. More issues than fit are refused by the use case, not here.
async fn spend_writes<P: IssuePorts>(
    state: &AppState<P>,
    actor: Actor,
    count: usize,
) -> Result<(), ApiError> {
    let writes = count.min(MAX_BULK_ISSUES).div_ceil(ISSUES_PER_WRITE);
    for _ in 1..writes {
        throttle::spend_write(state, actor.account_id.as_id()).await?;
    }
    Ok(())
}

/// The issues a request names. One that is not a UUID gets an identifier no
/// issue has, so the use case answers it as an issue that is not found,
/// after the permission, and it counts for the limit like any other.
struct Named {
    ids: Vec<IssueId>,
    /// What was sent instead of each made up identifier.
    sent: HashMap<IssueId, String>,
}

impl Named {
    fn new<G: IdGenerator>(texts: Vec<String>, generator: &G) -> Self {
        let mut made_up: HashMap<String, IssueId> = HashMap::new();
        let ids = texts
            .into_iter()
            .map(|text| match text.parse::<Id>() {
                Ok(id) => IssueId::new(id),
                Err(_) => *made_up
                    .entry(text)
                    .or_insert_with(|| IssueId::new(generator.generate())),
            })
            .collect();
        Self {
            ids,
            sent: made_up.into_iter().map(|(text, id)| (id, text)).collect(),
        }
    }
}

#[derive(Serialize)]
struct FailedResponse {
    issue_id: String,
    code: &'static str,
}

/// The refused issues, each with the code of its error, and named as it was
/// sent.
fn failed(
    failures: Vec<(IssueId, BulkFailure)>,
    sent: &HashMap<IssueId, String>,
) -> Vec<FailedResponse> {
    failures
        .into_iter()
        .map(|(issue, failure)| FailedResponse {
            issue_id: sent
                .get(&issue)
                .cloned()
                .unwrap_or_else(|| wire::id(issue.as_id())),
            code: ApiError::from(failure).code(),
        })
        .collect()
}

#[derive(Deserialize)]
pub(crate) struct ChangesRequest {
    issue_ids: Vec<String>,
    change: ChangeRequest,
}

/// What to change: a field that is missing is not changed, and `null`
/// empties it.
#[derive(Deserialize)]
struct ChangeRequest {
    /// An issue is always in a status: `null` is a malformed request.
    #[serde(default, deserialize_with = "present")]
    status_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    assignee_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    priority: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    sprint_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    version_id: Option<Option<String>>,
    #[serde(default)]
    add_labels: Vec<String>,
    #[serde(default)]
    remove_labels: Vec<String>,
}

impl ChangeRequest {
    /// Values that are not UUIDs are read as the edit and the move of one
    /// issue read them (see `wire`).
    fn into_change(self) -> Result<IssuesChange, ApiError> {
        let status = match self.status_id {
            None => Choice::Keep,
            Some(Some(status)) => Choice::Set(wire::issue_status_id(&status)),
            Some(None) => return Err(ApiError::malformed_request()),
        };
        let priority = match self.priority {
            None => Choice::Keep,
            Some(priority) => {
                Choice::Set(priority.as_deref().map(wire::parse_priority).transpose()?)
            }
        };
        Ok(IssuesChange {
            status,
            assignee: self.assignee_id.map_or(Choice::Keep, |assignee| {
                Choice::Set(assignee.as_deref().map(wire::issue_account_id))
            }),
            priority,
            sprint: self.sprint_id.map_or(SprintChoice::Keep, |sprint| {
                SprintChoice::of(sprint.as_deref().map(wire::issue_sprint_id))
            }),
            version: self.version_id.map_or(VersionChoice::Keep, |version| {
                VersionChoice::of(version.as_deref().map(wire::issue_version_id))
            }),
            add_labels: self.add_labels,
            remove_labels: self.remove_labels,
        })
    }
}

#[derive(Serialize)]
pub(crate) struct ChangesResponse {
    issues: Vec<IssueResponse>,
    failed: Vec<FailedResponse>,
}

/// `POST /organizations/{org}/projects/{project}/issues/changes` (E8-4).
pub(crate) async fn change<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<ChangesRequest>,
) -> Result<([(HeaderName, String); 1], Json<ChangesResponse>), ApiError> {
    let change = request.change.into_change()?;
    spend_writes(&state, actor, request.issue_ids.len()).await?;
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let named = Named::new(request.issue_ids, ports.ids());
    let outcome = ChangeIssues::new(
        ports.issues(),
        ports.issue_access(),
        ports.workflow_status(),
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
        ChangeIssuesCommand {
            issues: named.ids,
            change,
        },
    )
    .await?;
    Ok((
        [session::no_store()],
        Json(ChangesResponse {
            issues: outcome.issues.iter().map(IssueResponse::from).collect(),
            failed: failed(outcome.failed, &named.sent),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct DeletionsRequest {
    issue_ids: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct DeletionsResponse {
    deleted: Vec<String>,
    failed: Vec<FailedResponse>,
}

/// `POST /organizations/{org}/projects/{project}/issues/deletions` (E8-4).
pub(crate) async fn delete<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<DeletionsRequest>,
) -> Result<([(HeaderName, String); 1], Json<DeletionsResponse>), ApiError> {
    spend_writes(&state, actor, request.issue_ids.len()).await?;
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let named = Named::new(request.issue_ids, ports.ids());
    let BulkOutcome {
        issues,
        failed: failures,
    } = DeleteIssues::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_rules(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(actor, organization, project, named.ids)
    .await?;
    Ok((
        [session::no_store()],
        Json(DeletionsResponse {
            deleted: issues
                .iter()
                .map(|keyed| wire::id(keyed.issue.id().as_id()))
                .collect(),
            failed: failed(failures, &named.sent),
        }),
    ))
}
