//! Password resets by an Owner or Admin (E1-6): issuing the one-time code
//! and using it.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use ceiba_identity::application::{
    CompletePasswordReset, CompletePasswordResetCommand, IssuePasswordReset,
};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::IdentityPorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct IssuedResponse {
    code: String,
    expires_at: String,
}

/// `POST /organizations/{org}/members/{username}/password-reset`: the code
/// is shown once; only its hash is stored.
pub(crate) async fn issue<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, username)): PathParams<(String, String)>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    let issued = IssuePasswordReset::new(
        ports.accounts(),
        ports.organizations(),
        ports.password_resets(),
        ports.tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, &username)
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(IssuedResponse {
            code: issued.code.expose().to_owned(),
            expires_at: wire::instant(issued.expires_at),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct CompleteRequest {
    code: String,
    new_password: String,
}

/// `POST /password-resets`: the member chooses a new password with the
/// code. No session: the code is the proof.
pub(crate) async fn complete<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    JsonBody(request): JsonBody<CompleteRequest>,
) -> Result<StatusCode, ApiError> {
    let ports = &*state.ports;
    let _permit = state.password_checks.acquire()?;
    CompletePasswordReset::new(
        ports.accounts(),
        ports.organizations(),
        ports.password_resets(),
        ports.sessions(),
        ports.login_attempts(),
        ports.known_devices(),
        ports.hasher(),
        ports.tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(CompletePasswordResetCommand {
        code: request.code,
        new_password: request.new_password,
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
