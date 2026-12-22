//! Health probes for orchestration and load balancing (D65).
//!
//! `GET /api/v1/health/live` says only that the process is answering and
//! never touches storage. `GET /api/v1/health/ready` checks storage, so a
//! load balancer can stop sending requests to an instance that cannot serve.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use ceiba_kernel::StorageHealth;
use serde::Serialize;

use crate::error::ApiError;
use crate::ports::IdentityPorts;
use crate::state::AppState;

/// A successful health response says nothing except that it passed.
#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

/// Whether the process can answer HTTP requests, without checking storage.
pub(crate) async fn live() -> Response {
    passing_response()
}

/// Whether the main storage can answer a trivial query within two seconds.
pub(crate) async fn ready<P: IdentityPorts>(
    State(state): State<AppState<P>>,
) -> Result<Response, ApiError> {
    match tokio::time::timeout(Duration::from_secs(2), state.ports.health().check()).await {
        Ok(Ok(())) => Ok(passing_response()),
        Ok(Err(error)) => Err(ApiError::storage_unavailable(error.message)),
        Err(_) => Err(ApiError::storage_unavailable(
            "the storage did not answer within 2 s",
        )),
    }
}

fn passing_response() -> Response {
    let mut response = Json(HealthResponse { status: "pass" }).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/health+json"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[cfg(test)]
mod tests {
    use super::passing_response;
    use axum::body::to_bytes;
    use axum::http::header;

    #[tokio::test]
    async fn successful_response_has_only_the_health_status_and_no_cache() {
        let response = passing_response();
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/health+json"
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let body = match to_bytes(response.into_body(), usize::MAX).await {
            Ok(body) => body,
            Err(error) => panic!("the health response body is unreadable: {error}"),
        };
        assert_eq!(body.as_ref(), br#"{"status":"pass"}"#);
    }
}
