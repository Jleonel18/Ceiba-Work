//! The credential of a request that does not come from a browser:
//! `Authorization: Bearer` (RFC 6750).

use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use ceiba_identity::application::{AuthenticateAccessToken, TokenBearer};

use crate::error::ApiError;
use crate::observe;
use crate::ports::IdentityPorts;
use crate::state::AppState;

/// The token of the request, if it carries exactly one
/// `Authorization: Bearer <token>`. The scheme ignores case (RFC 9110);
/// anything else, two headers included, is no token.
pub(crate) fn token(headers: &HeaderMap) -> Option<&str> {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let value = values.next().filter(|_| values.next().is_none())?;
    let visible = |byte: &u8| *byte == b' ' || (b'!'..=b'~').contains(byte);
    if !value.as_bytes().iter().all(visible) {
        return None;
    }
    let (scheme, token) = value.to_str().ok()?.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("Bearer") && !token.contains(' ')).then_some(token)
}

/// Whoever the personal token of the request acts as (E1-12, D73). A cookie
/// is never looked at, so no page of a browser can act through it.
pub(crate) struct Bearer(pub(crate) TokenBearer);

impl<P: IdentityPorts> FromRequestParts<AppState<P>> for Bearer {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState<P>,
    ) -> Result<Self, Self::Rejection> {
        let token = token(&parts.headers).ok_or_else(ApiError::invalid_access_token)?;
        let ports = &*state.ports;
        let bearer = AuthenticateAccessToken::new(
            ports.accounts(),
            ports.organizations(),
            ports.access_tokens(),
            ports.tokens(),
            ports.clock(),
        )
        .execute(token)
        .await?;
        observe::record_account(bearer.account_id);
        Ok(Self(bearer))
    }
}
