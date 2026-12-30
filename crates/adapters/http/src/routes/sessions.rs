//! `/sessions`: logging in, listing one's sessions and closing them (E1-3).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{AppendHeaders, IntoResponse, Response};
use ceiba_identity::application::{
    ListSessions, LogIn, LogInCommand, LogInError, LogOut, LoggedIn, ReactivateAccount,
    ReactivateAccountError,
};
use ceiba_identity::domain::SessionId;
use ceiba_kernel::{Clock, Id};
use serde::{Deserialize, Serialize};

use crate::cookie;
use crate::error::ApiError;
use crate::error_mapping::{changed_meanwhile, log_in_error, session_not_found};
use crate::json::{JsonBody, PathParams};
use crate::observe;
use crate::ports::IdentityPorts;
use crate::session::{self, CurrentSession, MaybeSession};
use crate::state::AppState;
use crate::wire;

#[derive(Deserialize)]
pub(crate) struct LogInRequest {
    username: String,
    password: String,
    /// What the client calls the device, to tell sessions apart.
    device: Option<String>,
}

/// The token is never here: it travels only in the cookie, out of reach of
/// the page's scripts (D27).
#[derive(Serialize)]
pub(crate) struct LogInResponse {
    session_id: String,
    expires_at: String,
}

/// `POST /sessions`: logs in with username and password. The session goes
/// to the browser in an `HttpOnly` cookie.
///
/// The mark of known device the browser keeps (E1-11) goes to the use case,
/// which counts the attempt apart when it is one of the account's devices.
/// When the login makes the browser a known device, the new mark goes in a
/// second cookie; like the session token, never in the body.
///
/// The right password of an account its person deactivated answers 403
/// `account_deactivated` (E1-10): [`reactivate`] brings it back.
pub(crate) async fn log_in<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    headers: HeaderMap,
    JsonBody(request): JsonBody<LogInRequest>,
) -> Result<Response, ApiError> {
    let _permit = state.password_checks.acquire()?;
    let logged_in = log_in_use_case(&state)
        .execute(command(request, &headers))
        .await
        .map_err(|error| refused_login(error, &state))?;
    hand_over(&state, &logged_in)
}

/// `POST /sessions/reactivation`: whoever deactivated their account comes
/// back (E1-10). It takes what `POST /sessions` takes, with the same limits,
/// and answers the same.
pub(crate) async fn reactivate<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    headers: HeaderMap,
    JsonBody(request): JsonBody<LogInRequest>,
) -> Result<Response, ApiError> {
    let ports = &*state.ports;
    let _permit = state.password_checks.acquire()?;
    let logged_in = ReactivateAccount::new(
        log_in_use_case(&state),
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(command(request, &headers))
    .await
    .map_err(|error| match error {
        ReactivateAccountError::LogIn(error) => refused_login(error, &state),
        ReactivateAccountError::Changed => changed_meanwhile(),
    })?;
    hand_over(&state, &logged_in)
}

fn command(request: LogInRequest, headers: &HeaderMap) -> LogInCommand {
    LogInCommand {
        username: request.username,
        password: request.password,
        device: request.device,
        device_token: cookie::device_token(headers).map(str::to_owned),
    }
}

type LogInOf<'a, P> = LogIn<
    'a,
    <P as IdentityPorts>::Accounts,
    <P as IdentityPorts>::Sessions,
    <P as IdentityPorts>::LoginAttempts,
    <P as IdentityPorts>::KnownDevices,
    <P as IdentityPorts>::Hasher,
    <P as IdentityPorts>::Tokens,
    <P as IdentityPorts>::Events,
    <P as IdentityPorts>::Clock,
    <P as IdentityPorts>::Ids,
>;

fn log_in_use_case<P: IdentityPorts>(state: &AppState<P>) -> LogInOf<'_, P> {
    let ports = &*state.ports;
    LogIn::new(
        ports.accounts(),
        ports.sessions(),
        ports.login_attempts(),
        ports.known_devices(),
        ports.hasher(),
        ports.tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        state.config.session_policy,
        state.config.login_throttle,
    )
}

fn refused_login<P: IdentityPorts>(error: LogInError, state: &AppState<P>) -> ApiError {
    // The log of the failed login names the account, if there is one; the
    // answer never does (D64).
    if let LogInError::InvalidCredentials {
        account: Some(account),
    } = &error
    {
        observe::record_account(*account);
    }
    // Its wait is counted from the server's clock, which `From` lacks.
    log_in_error(error, state.ports.clock().now())
}

/// The answer with a new session, which travels only in its cookie.
fn hand_over<P: IdentityPorts>(
    state: &AppState<P>,
    logged_in: &LoggedIn,
) -> Result<Response, ApiError> {
    let ports = &*state.ports;
    let session_headers = session::hand_over_session(
        &state.config,
        &logged_in.token,
        ports.clock().now(),
        logged_in.expires_at,
    )?;
    let device_header = logged_in
        .device_token
        .as_ref()
        .map(|token| session::hand_over_device(&state.config, token))
        .transpose()?;
    // Appended, not inserted: both cookies need their own `Set-Cookie`.
    let headers = AppendHeaders(session_headers.into_iter().chain(device_header));
    let body = LogInResponse {
        session_id: wire::id(logged_in.session_id.as_id()),
        expires_at: wire::instant(logged_in.expires_at),
    };
    Ok((StatusCode::CREATED, headers, Json(body)).into_response())
}

#[derive(Serialize)]
pub(crate) struct SessionsResponse {
    sessions: Vec<SessionResponse>,
}

#[derive(Serialize)]
pub(crate) struct SessionResponse {
    id: String,
    device: Option<String>,
    status: &'static str,
    started_at: String,
    expires_at: String,
    revoked_at: Option<String>,
    /// The session of this request.
    current: bool,
}

/// `GET /sessions`: every session of the account, in the order the use
/// case gives (active first, newest first), with the current one marked.
/// It tells where and when the person signed in, so no cache keeps it.
pub(crate) async fn list<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
) -> Result<Response, ApiError> {
    let ports = &*state.ports;
    let sessions = ListSessions::new(ports.sessions(), ports.clock())
        .execute(session.account_id)
        .await?;
    let body = SessionsResponse {
        sessions: sessions
            .into_iter()
            .map(|summary| SessionResponse {
                id: wire::id(summary.id.as_id()),
                device: summary.device,
                status: wire::session_status(summary.status),
                started_at: wire::instant(summary.started_at),
                expires_at: wire::instant(summary.expires_at),
                revoked_at: summary.revoked_at.map(wire::instant),
                current: summary.id == session.session_id,
            })
            .collect(),
    };
    Ok(([session::no_store()], Json(body)).into_response())
}

/// `DELETE /sessions/current`: closes the session of this request and tells
/// the browser to forget its cookie.
///
/// It is idempotent: with no cookie, or one that does not work (unknown,
/// expired, already closed), it answers the same 204 and the same
/// instruction, because "this browser has no session" already holds. So two
/// requests that close the same session at once both succeed, and the answer
/// reveals nothing about which cookies exist.
pub(crate) async fn log_out_current<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    MaybeSession(session): MaybeSession,
) -> Result<Response, ApiError> {
    match session {
        Some(session) => close(&state, session, session.session_id).await,
        None => Ok((
            StatusCode::NO_CONTENT,
            session::forget_session(&state.config),
        )
            .into_response()),
    }
}

/// `DELETE /sessions/{id}`: closes one of the account's sessions, from any
/// of its devices. Another person's session, one that does not exist and an
/// identifier that is not a UUID get the same 404.
pub(crate) async fn log_out<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(id): PathParams<String>,
) -> Result<Response, ApiError> {
    let id = id.parse::<Id>().map_err(|_| session_not_found())?;
    close(&state, session, SessionId::new(id)).await
}

async fn close<P: IdentityPorts>(
    state: &AppState<P>,
    session: CurrentSession,
    closed: SessionId,
) -> Result<Response, ApiError> {
    let ports = &*state.ports;
    LogOut::new(ports.sessions(), ports.events(), ports.clock(), ports.ids())
        .execute(session.account_id, closed)
        .await?;
    if closed == session.session_id {
        // Its cookie no longer opens anything.
        return Ok((
            StatusCode::NO_CONTENT,
            session::forget_session(&state.config),
        )
            .into_response());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
