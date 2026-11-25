//! Watch preferences of an issue (E4-7, D50).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_issues::application::{ListIssueWatchers, UnwatchIssue, WatchIssue};
use ceiba_issues::domain::Watcher;
use serde::Serialize;

use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::IssuePorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
struct WatcherResponse {
    account_id: String,
    since: String,
}

impl From<&Watcher> for WatcherResponse {
    fn from(watcher: &Watcher) -> Self {
        Self {
            account_id: wire::id(watcher.account_id().as_id()),
            since: wire::instant(watcher.since()),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct WatchersResponse {
    watchers: Vec<WatcherResponse>,
}

/// `GET /organizations/{org}/projects/{project}/issues/{issue}/watchers`.
pub(crate) async fn list<P: IssuePorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
) -> Result<([(HeaderName, String); 1], Json<WatchersResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    let watchers = ListIssueWatchers::new(ports.issues(), ports.issue_access())
        .execute(actor, organization, project, issue)
        .await?;
    Ok((
        [session::no_store()],
        Json(WatchersResponse {
            watchers: watchers.iter().map(WatcherResponse::from).collect(),
        }),
    ))
}

/// `PUT /organizations/{org}/projects/{project}/issues/{issue}/watchers/me`.
pub(crate) async fn watch<P: IssuePorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
) -> Result<(StatusCode, [(HeaderName, String); 1]), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    WatchIssue::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(actor, organization, project, issue)
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}

/// `DELETE /organizations/{org}/projects/{project}/issues/{issue}/watchers/me`.
pub(crate) async fn unwatch<P: IssuePorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
) -> Result<(StatusCode, [(HeaderName, String); 1]), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    UnwatchIssue::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(actor, organization, project, issue)
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}
