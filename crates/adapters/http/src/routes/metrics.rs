//! Prometheus metrics for request duration, method, route template, status,
//! and active requests (D65). Only operators who hold the configured bearer
//! token may read them; the endpoint does not exist in local mode.

use axum::extract::State;
use axum::http::header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::config::MetricsToken;
use crate::error::ApiError;
use crate::ports::PlanningPorts;
use crate::state::AppState;

/// `GET /metrics`: the metrics of this process, for the holder of the token.
pub(crate) async fn scrape<P: PlanningPorts>(
    State(state): State<AppState<P>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Some(token) = state.config.metrics_token.as_ref() else {
        return Err(ApiError::not_found());
    };
    if !authorized(&headers, token) {
        return Err(ApiError::invalid_metrics_token());
    }

    let mut response = state.metrics.render().into_response();
    *response.status_mut() = StatusCode::OK;
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// Whether the request carries exactly one `Authorization: Bearer <token>`
/// with the configured token. The scheme ignores case (RFC 9110); anything
/// else, two headers included, is refused.
fn authorized(headers: &HeaderMap, token: &MetricsToken) -> bool {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let Some(value) = values.next() else {
        return false;
    };
    if values.next().is_some() {
        return false;
    }

    let bytes = value.as_bytes();
    if bytes
        .iter()
        .any(|byte| *byte != b' ' && !(b'!'..=b'~').contains(byte))
    {
        return false;
    }
    let Ok(value) = std::str::from_utf8(bytes) else {
        return false;
    };
    if value.matches(' ').count() != 1 {
        return false;
    }
    let Some((scheme, presented)) = value.split_once(' ') else {
        return false;
    };
    scheme.eq_ignore_ascii_case("Bearer") && token.matches(presented.as_bytes())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::http::{HeaderMap, HeaderValue};

    use super::{AUTHORIZATION, MetricsToken, authorized};

    #[test]
    fn authorization_requires_one_visible_bearer_value_and_exactly_one_space() {
        let token = MetricsToken::new("metricas-de-prueba-0123456789abcdef").unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_static("bEaReR metricas-de-prueba-0123456789abcdef"),
        );
        assert!(authorized(&headers, &token));

        for value in [
            &b"Bearer  metricas-de-prueba-0123456789abcdef"[..],
            &b"Bearer metricas-de-prueba-0123456789abcdef "[..],
            &b"Bearer\tmetricas-de-prueba-0123456789abcdef"[..],
            &b"Bearer metricas-de-prueba-0123456789abcde\x80"[..],
        ] {
            headers.insert(AUTHORIZATION, HeaderValue::from_bytes(value).unwrap());
            assert!(!authorized(&headers, &token), "{value:?}");
        }

        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_static("Bearer metricas-de-prueba-0123456789abcdef"),
        );
        headers.append(
            AUTHORIZATION,
            HeaderValue::from_static("Bearer metricas-de-prueba-0123456789abcdef"),
        );
        assert!(!authorized(&headers, &token));
    }
}
