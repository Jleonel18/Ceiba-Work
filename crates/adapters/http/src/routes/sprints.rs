//! The sprints of a project (E6-1): list, create, edit, start (E6-2) and
//! close them (E6-3).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_planning::application::{
    CloseSprint, CreateSprint, EditSprint, ListSprints, SprintClose, SprintDraft, SprintEdit,
    SprintStart, StartSprint,
};
use ceiba_planning::domain::{Sprint, SprintState};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::PlanningPorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct SprintResponse {
    sprint_id: String,
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    state: &'static str,
    revision: u64,
    created_at: String,
    updated_at: String,
}

impl From<&Sprint> for SprintResponse {
    fn from(sprint: &Sprint) -> Self {
        Self {
            sprint_id: wire::id(sprint.id().as_id()),
            name: sprint.name().as_str().to_owned(),
            goal: sprint.goal().map(|goal| goal.as_str().to_owned()),
            start_date: sprint.start_date().map(|date| date.to_string()),
            end_date: sprint.end_date().map(|date| date.to_string()),
            state: sprint.state().as_str(),
            revision: sprint.revision(),
            created_at: wire::instant(sprint.created_at()),
            updated_at: wire::instant(sprint.updated_at()),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct StartSprintRequest {
    revision: u64,
}

#[derive(Serialize)]
pub(crate) struct SprintsResponse {
    sprints: Vec<SprintResponse>,
}

/// `GET /organizations/{org}/projects/{project}/sprints`.
pub(crate) async fn list<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<([(HeaderName, String); 1], Json<SprintsResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, session.account_id)?;
    let ports = &*state.ports;
    let sprints = ListSprints::new(ports.sprints(), ports.planning_access())
        .execute(actor, organization, project)
        .await?;
    Ok((
        [session::no_store()],
        Json(SprintsResponse {
            sprints: sprints.iter().map(SprintResponse::from).collect(),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct SprintRequest {
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
}

/// `POST /organizations/{org}/projects/{project}/sprints`.
pub(crate) async fn create<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<SprintRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<SprintResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, session.account_id)?;
    let ports = &*state.ports;
    let sprint = CreateSprint::new(
        ports.sprints(),
        ports.planning_access(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        SprintDraft {
            name: request.name,
            goal: request.goal,
            start_date: request.start_date,
            end_date: request.end_date,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(SprintResponse::from(&sprint)),
    ))
}

#[derive(Deserialize)]
pub(crate) struct EditSprintRequest {
    revision: u64,
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
}

/// `PUT /organizations/{org}/projects/{project}/sprints/{sprint}`.
pub(crate) async fn edit<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, sprint)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<EditSprintRequest>,
) -> Result<([(HeaderName, String); 1], Json<SprintResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, session.account_id)?;
    let sprint_id = wire::sprint_id(&sprint);
    let ports = &*state.ports;
    let edited = EditSprint::new(
        ports.sprints(),
        ports.planning_access(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        sprint_id,
        SprintEdit {
            revision: request.revision,
            name: request.name,
            goal: request.goal,
            start_date: request.start_date,
            end_date: request.end_date,
        },
    )
    .await?;
    debug_assert!(matches!(
        edited.state(),
        SprintState::Planned | SprintState::Active
    ));
    Ok(([session::no_store()], Json(SprintResponse::from(&edited))))
}

/// `POST /organizations/{org}/projects/{project}/sprints/{sprint}/start`.
pub(crate) async fn start<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, sprint)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<StartSprintRequest>,
) -> Result<([(HeaderName, String); 1], Json<SprintResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, session.account_id)?;
    let sprint_id = wire::sprint_id(&sprint);
    let ports = &*state.ports;
    let started = StartSprint::new(
        ports.sprints(),
        ports.planning_access(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        sprint_id,
        SprintStart {
            revision: request.revision,
        },
    )
    .await?;
    Ok(([session::no_store()], Json(SprintResponse::from(&started))))
}

/// Closing a sprint (E6-3, D56): the revision read, and where its
/// unfinished issues go, a planned sprint or `null` for the backlog.
#[derive(Deserialize)]
pub(crate) struct CloseSprintRequest {
    revision: u64,
    /// Read as text so that one that is not a UUID is
    /// `destination_not_planned`, after the permission.
    move_to: Option<String>,
}

/// `POST /organizations/{org}/projects/{project}/sprints/{sprint}/close`.
pub(crate) async fn close<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, sprint)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<CloseSprintRequest>,
) -> Result<([(HeaderName, String); 1], Json<SprintResponse>), ApiError> {
    let (actor, organization, project) =
        wire::planning_place(&organization, &project, session.account_id)?;
    let sprint_id = wire::sprint_id(&sprint);
    let ports = &*state.ports;
    let closed = CloseSprint::new(
        ports.sprints(),
        ports.planning_access(),
        ports.planning_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        sprint_id,
        SprintClose {
            revision: request.revision,
            move_to: request.move_to.as_deref().map(wire::sprint_id),
        },
    )
    .await?;
    Ok(([session::no_store()], Json(SprintResponse::from(&closed))))
}
