//! `/accounts`: registering with the team code of an organization (E1-2).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use ceiba_identity::application::{RegisterWithTeamCode, RegisterWithTeamCodeCommand};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::JsonBody;
use crate::ports::IdentityPorts;
use crate::state::AppState;
use crate::wire;

#[derive(Deserialize)]
pub(crate) struct RegisterRequest {
    team_code: String,
    username: String,
    email: String,
    password: String,
}

#[derive(Serialize)]
pub(crate) struct RegisterResponse {
    account_id: String,
}

/// `POST /accounts`: a person joins an organization as a Member with its
/// team code, creating their account.
pub(crate) async fn register<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    JsonBody(request): JsonBody<RegisterRequest>,
) -> Result<(StatusCode, Json<RegisterResponse>), ApiError> {
    let ports = &*state.ports;
    let _permit = state.password_checks.acquire()?;
    let account_id = RegisterWithTeamCode::new(
        ports.organizations(),
        ports.hasher(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(RegisterWithTeamCodeCommand {
        team_code: request.team_code,
        username: request.username,
        email: request.email,
        password: request.password,
    })
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(RegisterResponse {
            account_id: wire::id(account_id.as_id()),
        }),
    ))
}
