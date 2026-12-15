//! `/workspace`: opening the local workspace on the first launch of the
//! desktop (E13-1, D63). Only in local mode.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use ceiba_identity::application::{OpenLocalWorkspace, OpenLocalWorkspaceCommand};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::JsonBody;
use crate::ports::IdentityPorts;
use crate::state::AppState;
use crate::wire;

#[derive(Deserialize)]
pub(crate) struct OpenRequest {
    username: String,
    organization_name: String,
}

#[derive(Serialize)]
pub(crate) struct OpenResponse {
    account_id: String,
    organization_id: String,
}

/// `POST /workspace`: the person of the desktop gets the local account and
/// its organization, of which it is Owner, with neither email nor password.
/// No cookie is handed over: in local mode every request already acts as
/// that account. Once open, it answers `registration_closed`, like founding
/// a second organization.
pub(crate) async fn open<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    JsonBody(request): JsonBody<OpenRequest>,
) -> Result<(StatusCode, Json<OpenResponse>), ApiError> {
    let ports = &*state.ports;
    let opened = OpenLocalWorkspace::new(
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        ports.team_codes(),
    )
    .execute(OpenLocalWorkspaceCommand {
        username: request.username,
        organization_name: request.organization_name,
    })
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(OpenResponse {
            account_id: wire::id(opened.account_id.as_id()),
            organization_id: wire::id(opened.organization_id.as_id()),
        }),
    ))
}
