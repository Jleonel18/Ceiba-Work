//! Authentication: who is behind a request. On a server, the account of its
//! session cookie; in local mode (D63), the workspace's local account.

use axum::extract::FromRequestParts;
use axum::http::header::SET_COOKIE;
use axum::http::request::Parts;
use axum::http::{HeaderName, header};
use axum::response::{IntoResponse, Response};
use ceiba_identity::application::{Authenticate, AuthenticateError, FindLocalAccount};
use ceiba_identity::domain::{AccountId, SessionId, SessionToken};
use ceiba_kernel::Timestamp;

use crate::config::HttpConfig;
use crate::cookie;
use crate::error::ApiError;
use crate::observe;
use crate::ports::IdentityPorts;
use crate::state::AppState;
use crate::throttle;
use crate::wire;

/// The account and session of a request whose session cookie works. A
/// handler that takes it only runs for an authenticated request; the
/// permission is still the use case's to decide.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CurrentSession {
    pub(crate) account_id: AccountId,
    pub(crate) session_id: SessionId,
}

impl<P: IdentityPorts> FromRequestParts<AppState<P>> for CurrentSession {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState<P>,
    ) -> Result<Self, Self::Rejection> {
        match authenticate(parts, state).await {
            // A write spends its account's budget once the session is
            // known, before the handler reads the body (D51).
            Ok(Some(session)) if throttle::is_write(&parts.method) => {
                throttle::spend_write(state, session.account_id.as_id())
                    .await
                    .map_err(IntoResponse::into_response)?;
                Ok(session)
            }
            Ok(Some(session)) => Ok(session),
            Ok(None) => Err(ApiError::invalid_session().into_response()),
            // A cookie that no longer works is useless to the browser: it is
            // told to forget it, so it stops sending it.
            Err(error @ AuthenticateError::InvalidSession) => {
                Err((forget_session(&state.config), ApiError::from(error)).into_response())
            }
            Err(error @ AuthenticateError::Storage(_)) => {
                Err(ApiError::from(error).into_response())
            }
        }
    }
}

/// The account a request acts as: the account of its session on a server,
/// and the local account in local mode (D63). The routes that are the same
/// in both modes take it; those that need the session itself (closing it,
/// changing the password) take [`CurrentSession`], and exist only on a
/// server. A handler that takes it only runs for an authenticated request;
/// the permission is still the use case's to decide.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Actor {
    pub(crate) account_id: AccountId,
}

impl<P: IdentityPorts> FromRequestParts<AppState<P>> for Actor {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState<P>,
    ) -> Result<Self, Self::Rejection> {
        if !state.config.local_mode {
            let session = CurrentSession::from_request_parts(parts, state).await?;
            return Ok(Self {
                account_id: session.account_id,
            });
        }
        // No cookie is read: whoever reaches the adapter in local mode is the
        // person of the desktop. Before the workspace is open there is nobody
        // to act as, which answers as without a session.
        let account_id = FindLocalAccount::new(state.ports.accounts())
            .execute()
            .await
            .map_err(|error| ApiError::from(error).into_response())?
            .ok_or_else(|| ApiError::invalid_session().into_response())?;
        observe::record_account(account_id);
        if throttle::is_write(&parts.method) {
            throttle::spend_write(state, account_id.as_id())
                .await
                .map_err(IntoResponse::into_response)?;
        }
        Ok(Self { account_id })
    }
}

/// The session of a request if its cookie works, and `None` if it has no
/// cookie or the cookie does not work (unknown, expired, revoked). For the
/// routes that hold when there is no session either, such as closing one. A
/// storage failure is still an error.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MaybeSession(pub(crate) Option<CurrentSession>);

impl<P: IdentityPorts> FromRequestParts<AppState<P>> for MaybeSession {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState<P>,
    ) -> Result<Self, Self::Rejection> {
        match authenticate(parts, state).await {
            Ok(session) => Ok(Self(session)),
            Err(AuthenticateError::InvalidSession) => Ok(Self(None)),
            Err(error @ AuthenticateError::Storage(_)) => {
                Err(ApiError::from(error).into_response())
            }
        }
    }
}

/// `Ok(None)` when the request carries no session cookie.
async fn authenticate<P: IdentityPorts>(
    parts: &Parts,
    state: &AppState<P>,
) -> Result<Option<CurrentSession>, AuthenticateError> {
    let Some(token) = cookie::session_token(&parts.headers) else {
        return Ok(None);
    };
    let ports = &*state.ports;
    let authenticated = Authenticate::new(
        ports.accounts(),
        ports.sessions(),
        ports.tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        state.config.session_policy,
    )
    .execute(token)
    .await?;
    observe::record_account(authenticated.account_id);
    Ok(Some(CurrentSession {
        account_id: authenticated.account_id,
        session_id: authenticated.session_id,
    }))
}

/// Headers that hand a new session to the browser, valid until
/// `expires_at`.
pub(crate) fn hand_over_session(
    config: &HttpConfig,
    token: &SessionToken,
    now: Timestamp,
    expires_at: Timestamp,
) -> Result<[(HeaderName, String); 2], ApiError> {
    let token = token.expose();
    if !cookie::is_cookie_value(token) {
        return Err(ApiError::internal(
            "a session token has characters a cookie cannot carry",
        ));
    }
    let max_age = wire::seconds_until(now, expires_at);
    Ok([
        (
            SET_COOKIE,
            cookie::session_cookie(token, max_age, config.secure_cookies),
        ),
        no_store(),
    ])
}

/// Header that hands a new mark of known device to the browser (E1-11).
pub(crate) fn hand_over_device(
    config: &HttpConfig,
    token: &SessionToken,
) -> Result<(HeaderName, String), ApiError> {
    let token = token.expose();
    if !cookie::is_cookie_value(token) {
        return Err(ApiError::internal(
            "a device mark has characters a cookie cannot carry",
        ));
    }
    Ok((
        SET_COOKIE,
        cookie::device_cookie(token, config.secure_cookies),
    ))
}

/// Header that tells the browser to forget its session cookie.
pub(crate) fn forget_session(config: &HttpConfig) -> [(HeaderName, String); 1] {
    [(
        SET_COOKIE,
        cookie::deleted_session_cookie(config.secure_cookies),
    )]
}

/// Header for responses that carry a secret or a session: no cache keeps
/// them (D27).
pub(crate) fn no_store() -> (HeaderName, String) {
    (header::CACHE_CONTROL, "no-store".to_owned())
}
