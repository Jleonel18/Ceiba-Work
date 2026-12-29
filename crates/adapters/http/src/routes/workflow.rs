//! The workflow of a project (E5-1, D38): its statuses, their groups, the
//! default done status and the board. Every change answers with the
//! workflow as it was saved, so the interface never asks for it again.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_workflow::application::{ConfigureWorkflow, ViewWorkflow, WorkflowChange};
use ceiba_workflow::domain::{ColumnLayout, WipLimit, Workflow};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::WorkflowPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct WorkflowResponse {
    statuses: Vec<StatusResponse>,
    default_done: String,
    board: BoardResponse,
}

#[derive(Serialize)]
pub(crate) struct StatusResponse {
    status_id: String,
    name: String,
    category: &'static str,
    /// Being removed: removing it again ends it (D42).
    retiring: bool,
}

#[derive(Serialize)]
pub(crate) struct BoardResponse {
    mode: &'static str,
    columns: Vec<ColumnResponse>,
}

#[derive(Serialize)]
pub(crate) struct ColumnResponse {
    name: String,
    statuses: Vec<String>,
    /// The limit of issues of the column, if it has one (E5-2, D99).
    wip_limit: Option<u32>,
}

impl From<&Workflow> for WorkflowResponse {
    fn from(workflow: &Workflow) -> Self {
        let board = workflow.board();
        Self {
            statuses: workflow
                .statuses()
                .iter()
                .map(|status| StatusResponse {
                    status_id: wire::id(status.id().as_id()),
                    name: status.name().as_str().to_owned(),
                    category: wire::status_category(status.category()),
                    retiring: status.is_retiring(),
                })
                .collect(),
            default_done: wire::id(workflow.default_done().as_id()),
            board: BoardResponse {
                mode: wire::board_mode(board.mode),
                columns: board
                    .columns
                    .into_iter()
                    .map(|column| ColumnResponse {
                        name: column.name.as_str().to_owned(),
                        wip_limit: column.wip_limit.map(WipLimit::get),
                        statuses: column
                            .statuses
                            .into_iter()
                            .map(|id| wire::id(id.as_id()))
                            .collect(),
                    })
                    .collect(),
            },
        }
    }
}

type Answer = ([(HeaderName, String); 1], Json<WorkflowResponse>);

fn answer(workflow: &Workflow) -> Answer {
    (
        [session::no_store()],
        Json(WorkflowResponse::from(workflow)),
    )
}

/// Runs a change as the actor of the request and answers with the saved
/// workflow.
async fn change<P: WorkflowPorts>(
    state: &AppState<P>,
    actor: &Actor,
    organization: &str,
    project: &str,
    change: WorkflowChange,
) -> Result<Answer, ApiError> {
    let (actor, organization, project) =
        wire::workflow_place(organization, project, actor.account_id)?;
    let ports = &*state.ports;
    let workflow = ConfigureWorkflow::new(
        ports.workflows(),
        ports.workflow_access(),
        ports.status_retirement(),
        ports.active_sprints(),
        ports.workflow_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(actor, organization, project, change)
    .await?;
    Ok(answer(&workflow))
}

/// `GET /organizations/{org}/projects/{project}/workflow`.
pub(crate) async fn show<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<Answer, ApiError> {
    let (actor, organization, project) =
        wire::workflow_place(&organization, &project, actor.account_id)?;
    let ports = &*state.ports;
    let workflow = ViewWorkflow::new(ports.workflows(), ports.workflow_access())
        .execute(actor, organization, project)
        .await?;
    Ok(answer(&workflow))
}

#[derive(Deserialize)]
pub(crate) struct NewStatusRequest {
    name: String,
    /// Read as text so that an unknown group is `unknown_status_category`
    /// (422), not a malformed body.
    category: String,
}

/// `POST /organizations/{org}/projects/{project}/workflow/statuses`.
pub(crate) async fn add_status<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<NewStatusRequest>,
) -> Result<(StatusCode, Answer), ApiError> {
    let category = wire::parse_status_category(&request.category)?;
    let added = WorkflowChange::AddStatus {
        name: request.name,
        category,
    };
    let saved = change(&state, &actor, &organization, &project, added).await?;
    Ok((StatusCode::CREATED, saved))
}

/// `DELETE /organizations/{org}/projects/{project}/workflow/statuses/{status}`.
pub(crate) async fn remove_status<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, status)): PathParams<(String, String, String)>,
) -> Result<Answer, ApiError> {
    let status = wire::status_id(&status)?;
    let removed = WorkflowChange::RemoveStatus { status };
    change(&state, &actor, &organization, &project, removed).await
}

#[derive(Deserialize)]
pub(crate) struct NameRequest {
    name: String,
}

/// `PUT /organizations/{org}/projects/{project}/workflow/statuses/{status}/name`.
pub(crate) async fn rename_status<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, status)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<NameRequest>,
) -> Result<Answer, ApiError> {
    let status = wire::status_id(&status)?;
    let renamed = WorkflowChange::RenameStatus {
        status,
        name: request.name,
    };
    change(&state, &actor, &organization, &project, renamed).await
}

#[derive(Deserialize)]
pub(crate) struct CategoryRequest {
    category: String,
}

/// `PUT /organizations/{org}/projects/{project}/workflow/statuses/{status}/category`.
pub(crate) async fn change_category<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, status)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<CategoryRequest>,
) -> Result<Answer, ApiError> {
    let status = wire::status_id(&status)?;
    let category = wire::parse_status_category(&request.category)?;
    let moved = WorkflowChange::ChangeCategory { status, category };
    change(&state, &actor, &organization, &project, moved).await
}

#[derive(Deserialize)]
pub(crate) struct OrderRequest {
    statuses: Vec<String>,
}

/// `PUT /organizations/{org}/projects/{project}/workflow/order`: every
/// status, in the new order.
pub(crate) async fn reorder<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<OrderRequest>,
) -> Result<Answer, ApiError> {
    let order = request
        .statuses
        .iter()
        .map(|status| wire::status_id(status))
        .collect::<Result<Vec<_>, _>>()?;
    let reordered = WorkflowChange::Reorder { order };
    change(&state, &actor, &organization, &project, reordered).await
}

#[derive(Deserialize)]
pub(crate) struct ColumnsRequest {
    /// The columns as they were read; if they are others by now, the answer
    /// is `changed_meanwhile`.
    from: Vec<ColumnRequest>,
    columns: Vec<ColumnRequest>,
}

#[derive(Deserialize)]
struct ColumnRequest {
    name: Option<String>,
    statuses: Vec<String>,
    wip_limit: Option<u32>,
}

fn layout(columns: Vec<ColumnRequest>) -> Result<Vec<ColumnLayout>, ApiError> {
    columns
        .into_iter()
        .map(|column| {
            Ok(ColumnLayout {
                name: column.name,
                wip_limit: column.wip_limit,
                statuses: column
                    .statuses
                    .iter()
                    .map(|status| wire::status_id(status))
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect()
}

/// `PUT /organizations/{org}/projects/{project}/workflow/columns` (E5-5):
/// every column of the board, from left to right, naming each status once.
pub(crate) async fn configure_columns<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<ColumnsRequest>,
) -> Result<Answer, ApiError> {
    let configured = WorkflowChange::ConfigureColumns {
        from: layout(request.from)?,
        columns: layout(request.columns)?,
    };
    change(&state, &actor, &organization, &project, configured).await
}

#[derive(Deserialize)]
pub(crate) struct ModeRequest {
    /// Read as text so that an unknown one is `unknown_board_mode` (422),
    /// not a malformed body.
    mode: String,
}

/// `PUT /organizations/{org}/projects/{project}/workflow/mode` (E5-3): by
/// sprints or continuous.
pub(crate) async fn set_board_mode<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<ModeRequest>,
) -> Result<Answer, ApiError> {
    let mode = wire::parse_board_mode(&request.mode)?;
    let chosen = WorkflowChange::SetBoardMode { mode };
    change(&state, &actor, &organization, &project, chosen).await
}

#[derive(Deserialize)]
pub(crate) struct DefaultDoneRequest {
    status_id: String,
}

/// `PUT /organizations/{org}/projects/{project}/workflow/default-done`.
pub(crate) async fn set_default_done<P: WorkflowPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<DefaultDoneRequest>,
) -> Result<Answer, ApiError> {
    let status = wire::status_id(&request.status_id)?;
    let chosen = WorkflowChange::SetDefaultDone { status };
    change(&state, &actor, &organization, &project, chosen).await
}
