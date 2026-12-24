//! The versions of a project (E7-1, D84): list, create, edit and release
//! them.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_planning::application::{
    ListVersions, ReleaseVersion, SaveVersion, VersionDraft, VersionRelease,
};
use ceiba_planning::domain::Version;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::PlanningPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct VersionResponse {
    version_id: String,
    name: String,
    description: Option<String>,
    /// The expected date, `YYYY-MM-DD`.
    release_date: Option<String>,
    state: &'static str,
    /// When it was released, if it was.
    released_at: Option<String>,
    revision: u64,
    created_at: String,
    updated_at: String,
}

impl From<&Version> for VersionResponse {
    fn from(version: &Version) -> Self {
        Self {
            version_id: wire::id(version.id().as_id()),
            name: version.name().as_str().to_owned(),
            description: version.description().map(|text| text.as_str().to_owned()),
            release_date: version.release_date().map(|date| date.to_string()),
            state: version.state().as_str(),
            released_at: version.released_at().map(wire::instant),
            revision: version.revision(),
            created_at: wire::instant(version.created_at()),
            updated_at: wire::instant(version.updated_at()),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct VersionsResponse {
    versions: Vec<VersionResponse>,
}

/// `GET /organizations/{org}/projects/{project}/versions`: all of them, the
/// released ones too, since issues still name them.
pub(crate) async fn list<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<VersionsResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let versions = ListVersions::new(ports.versions(), ports.planning_access())
        .execute(actor, organization, project)
        .await?;
    Ok((
        [session::no_store()],
        Json(VersionsResponse {
            versions: versions.iter().map(VersionResponse::from).collect(),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct VersionRequest {
    name: String,
    description: Option<String>,
    release_date: Option<String>,
}

impl From<VersionRequest> for VersionDraft {
    fn from(request: VersionRequest) -> Self {
        Self {
            name: request.name,
            description: request.description,
            release_date: request.release_date,
        }
    }
}

/// `POST /organizations/{org}/projects/{project}/versions`.
pub(crate) async fn create<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<VersionRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<VersionResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let version = SaveVersion::new(
        ports.versions(),
        ports.planning_access(),
        ports.clock(),
        ports.ids(),
    )
    .create(actor, organization, project, request.into())
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(VersionResponse::from(&version)),
    ))
}

/// Every field of the version, with the revision the edit was made from.
#[derive(Deserialize)]
pub(crate) struct EditVersionRequest {
    revision: u64,
    name: String,
    description: Option<String>,
    release_date: Option<String>,
}

/// `PUT /organizations/{org}/projects/{project}/versions/{version}`.
pub(crate) async fn edit<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, version)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<EditVersionRequest>,
) -> Result<([(HeaderName, String); 1], Json<VersionResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let edited = SaveVersion::new(
        ports.versions(),
        ports.planning_access(),
        ports.clock(),
        ports.ids(),
    )
    .edit(
        actor,
        organization,
        project,
        wire::version_id(&version),
        request.revision,
        VersionDraft {
            name: request.name,
            description: request.description,
            release_date: request.release_date,
        },
    )
    .await?;
    Ok(([session::no_store()], Json(VersionResponse::from(&edited))))
}

/// The revision read, and where its open issues go: another unreleased
/// version, or `null` for none.
#[derive(Deserialize)]
pub(crate) struct ReleaseVersionRequest {
    revision: u64,
    /// Read as text so that one that is not a UUID is
    /// `destination_not_unreleased`, after the permission.
    move_to: Option<String>,
}

/// `POST /organizations/{org}/projects/{project}/versions/{version}/release`.
pub(crate) async fn release<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, version)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<ReleaseVersionRequest>,
) -> Result<([(HeaderName, String); 1], Json<VersionResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let released = ReleaseVersion::new(
        ports.versions(),
        ports.planning_access(),
        ports.planning_rules(),
        ports.open_issues(),
        ports.version_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        wire::version_id(&version),
        VersionRelease {
            revision: request.revision,
            move_to: request.move_to.as_deref().map(wire::version_id),
        },
    )
    .await?;
    Ok((
        [session::no_store()],
        Json(VersionResponse::from(&released)),
    ))
}
