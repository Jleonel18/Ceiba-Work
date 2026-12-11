//! `GET /server`: what anyone may know before signing in (D36).

use axum::Json;
use axum::extract::State;
use ceiba_identity::application::{FindLocalAccount, ViewServerStatus};
use serde::Serialize;

use crate::error::ApiError;
use crate::ports::IdentityPorts;
use crate::state::AppState;

#[derive(Serialize)]
pub(crate) struct ServerResponse {
    founded: bool,
    /// `"server"`, or `"local"` inside the desktop (D63), so the interface
    /// hides what does not exist with a single person.
    mode: &'static str,
    /// Only in local mode: whether the workspace is open, so the interface
    /// shows the first-launch screen while it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    open: Option<bool>,
}

/// `GET /server`: whether the server already has an organization, so the
/// interface takes the first visitor of a new server to found it (E1-1),
/// and which mode the API runs in. No session, and no budget of the client
/// address: it checks no password and no secret, and the interface asks it
/// every time it starts.
pub(crate) async fn show<P: IdentityPorts>(
    State(state): State<AppState<P>>,
) -> Result<Json<ServerResponse>, ApiError> {
    let ports = &*state.ports;
    let status = ViewServerStatus::new(ports.organizations())
        .execute()
        .await?;
    let (mode, open) = if state.config.local_mode {
        // Open when there is a local account to act as: the same answer
        // every other request gets.
        let local = FindLocalAccount::new(ports.accounts()).execute().await?;
        ("local", Some(local.is_some()))
    } else {
        ("server", None)
    };
    Ok(Json(ServerResponse {
        founded: status.founded,
        mode,
        open,
    }))
}
