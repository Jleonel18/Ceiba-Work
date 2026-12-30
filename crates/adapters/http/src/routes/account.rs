//! `/account`: what the account does to itself (E1-5).

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use ceiba_identity::application::{
    ChangePassword, ChangePasswordCommand, DeactivateAccount, DeactivateAccountCommand,
    PasswordChanged,
};
use ceiba_kernel::Clock;
use serde::Deserialize;

use crate::cookie;
use crate::error::ApiError;
use crate::error_mapping::{change_password_error, deactivate_account_error};
use crate::json::JsonBody;
use crate::ports::IdentityPorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;

#[derive(Deserialize)]
pub(crate) struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
}

/// `PUT /account/password`: changes the password, keeps this session and
/// closes the others. In the rare case that this session did not survive,
/// the browser is told to forget its cookie and logs in again.
///
/// The account's known devices are forgotten too (E1-11), except the one
/// whose mark this browser sends: the device cookie's path covers this
/// route for that reason. Its cookie stays as it is.
pub(crate) async fn change_password<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    headers: HeaderMap,
    JsonBody(request): JsonBody<ChangePasswordRequest>,
) -> Result<Response, ApiError> {
    let ports = &*state.ports;
    let _permit = state.password_checks.acquire()?;
    let changed = ChangePassword::new(
        ports.accounts(),
        ports.sessions(),
        ports.login_attempts(),
        ports.known_devices(),
        ports.hasher(),
        ports.tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        state.config.login_throttle,
    )
    .execute(
        session.account_id,
        session.session_id,
        ChangePasswordCommand {
            current_password: request.current_password,
            new_password: request.new_password,
            device_token: cookie::device_token(&headers).map(str::to_owned),
        },
    )
    .await
    // Its wait is counted from the server's clock, which `From` lacks.
    .map_err(|error| change_password_error(error, ports.clock().now()))?;
    Ok(match changed {
        PasswordChanged::CurrentSessionKept => StatusCode::NO_CONTENT.into_response(),
        PasswordChanged::LogInAgain => (
            StatusCode::NO_CONTENT,
            session::forget_session(&state.config),
        )
            .into_response(),
    })
}

#[derive(Deserialize)]
pub(crate) struct DeactivateAccountRequest {
    password: String,
}

/// `POST /account/deactivation`: the person deactivates their own account in
/// the whole server (E1-10), with their password. Every session closes,
/// this one too, so the browser forgets its cookie. The mark of known device
/// stays: it is of the browser, and it is there to come back with.
pub(crate) async fn deactivate<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    headers: HeaderMap,
    JsonBody(request): JsonBody<DeactivateAccountRequest>,
) -> Result<Response, ApiError> {
    let ports = &*state.ports;
    let _permit = state.password_checks.acquire()?;
    DeactivateAccount::new(
        ports.accounts(),
        ports.organizations(),
        ports.sessions(),
        ports.access_tokens(),
        ports.login_attempts(),
        ports.known_devices(),
        ports.hasher(),
        ports.tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        state.config.login_throttle,
    )
    .execute(
        session.account_id,
        session.session_id,
        DeactivateAccountCommand {
            password: request.password,
            device_token: cookie::device_token(&headers).map(str::to_owned),
        },
    )
    .await
    // Its wait is counted from the server's clock, which `From` lacks.
    .map_err(|error| deactivate_account_error(error, ports.clock().now()))?;
    Ok((
        StatusCode::NO_CONTENT,
        session::forget_session(&state.config),
    )
        .into_response())
}
