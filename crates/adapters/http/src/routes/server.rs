//! `GET /server`: what anyone may know before signing in (D36).

use axum::Json;
use axum::extract::State;
use ceiba_identity::application::ViewServerStatus;
use serde::Serialize;

use crate::error::ApiError;
use crate::ports::IdentityPorts;
use crate::state::AppState;

#[derive(Serialize)]
pub(crate) struct ServerResponse {
    founded: bool,
}

/// `GET /server`: whether the server already has an organization, so the
/// interface takes the first visitor of a new server to found it (E1-1).
/// No session, and no budget of the client address: it checks no password
/// and no secret, and the interface asks it every time it starts.
pub(crate) async fn show<P: IdentityPorts>(
    State(state): State<AppState<P>>,
) -> Result<Json<ServerResponse>, ApiError> {
    let status = ViewServerStatus::new(state.ports.organizations())
        .execute()
        .await?;
    Ok(Json(ServerResponse {
        founded: status.founded,
    }))
}
