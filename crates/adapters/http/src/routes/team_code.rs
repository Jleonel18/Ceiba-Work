//! `/organizations/{org}/team-code`: the code new members register with
//! (E1-2).

use axum::Json;
use axum::extract::State;
use ceiba_identity::application::{RegenerateTeamCode, ViewTeamCode};
use ceiba_identity::domain::TeamCode;
use serde::Serialize;

use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::IdentityPorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct TeamCodeResponse {
    team_code: String,
}

/// A secret: no cache keeps it.
fn secret(code: TeamCode) -> impl axum::response::IntoResponse {
    (
        [session::no_store()],
        Json(TeamCodeResponse {
            team_code: code.to_string(),
        }),
    )
}

/// `GET /organizations/{org}/team-code`.
pub(crate) async fn show<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    let code = ViewTeamCode::new(ports.accounts(), ports.organizations())
        .execute(session.account_id, organization)
        .await?;
    Ok(secret(code))
}

/// `POST /organizations/{org}/team-code`: the old code stops working.
pub(crate) async fn regenerate<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    let code = RegenerateTeamCode::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        ports.team_codes(),
    )
    .execute(session.account_id, organization)
    .await?;
    Ok(secret(code))
}
