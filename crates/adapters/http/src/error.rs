use std::sync::Arc;

use axum::Json;
use axum::extract::Request;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::config::HttpConfig;

/// The one error response of the adapter: a status and a stable code,
/// `{"error":{"code":"username_taken"}}`, with no human text. The user
/// interface chooses the words in each person's language (E13-5).
///
/// Build it from a use-case error with `?` or `ApiError::from` (see
/// `error_mapping`), never by hand in a handler, so every route answers the
/// same error with the same code.
#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    /// Seconds to wait before retrying, sent as `Retry-After`: every answer
    /// of a limit of E1-11 carries it (D28).
    retry_after: Option<u64>,
    /// What went wrong inside, for a 500 only. It never reaches the
    /// response: [`report_internal_errors`] hands it to
    /// [`HttpConfig::on_internal_error`].
    internal_detail: Option<String>,
}

impl ApiError {
    pub(crate) fn new(status: StatusCode, code: &'static str) -> Self {
        Self {
            status,
            code,
            retry_after: None,
            internal_detail: None,
        }
    }

    /// A failure of the server, not of the request: storage, randomness, a
    /// stored hash that cannot be read. The response only says
    /// `internal_error`.
    pub(crate) fn internal(detail: impl Into<String>) -> Self {
        Self {
            internal_detail: Some(detail.into()),
            ..Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        }
    }

    pub(crate) fn malformed_request() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "malformed_request")
    }

    pub(crate) fn invalid_session() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "invalid_session")
    }

    pub(crate) fn not_allowed() -> Self {
        Self::new(StatusCode::FORBIDDEN, "not_allowed")
    }

    pub(crate) fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found")
    }

    pub(crate) fn method_not_allowed() -> Self {
        Self::new(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed")
    }

    pub(crate) fn cross_site_request() -> Self {
        Self::new(StatusCode::FORBIDDEN, "cross_site_request")
    }

    pub(crate) fn payload_too_large() -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large")
    }

    /// The account must wait before another login is checked (per account,
    /// D28).
    pub(crate) fn too_many_attempts(retry_after: u64) -> Self {
        Self::new(StatusCode::TOO_MANY_REQUESTS, "too_many_attempts").retrying_after(retry_after)
    }

    /// The client address spent its budget of requests without session
    /// (D28).
    pub(crate) fn too_many_requests(retry_after: u64) -> Self {
        Self::new(StatusCode::TOO_MANY_REQUESTS, "too_many_requests").retrying_after(retry_after)
    }

    /// Every place to check a password is taken (D28). A place frees as
    /// soon as one check ends, so one second is enough.
    pub(crate) fn server_busy() -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "server_busy").retrying_after(1)
    }

    /// `Retry-After` is whole seconds, and zero would invite a retry that
    /// is refused again: at least one.
    fn retrying_after(self, seconds: u64) -> Self {
        Self {
            retry_after: Some(seconds.max(1)),
            ..self
        }
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: ErrorCode,
}

#[derive(Serialize)]
struct ErrorCode {
    code: &'static str,
}

/// The detail of a 500, carried in the extensions of the response (never
/// sent) from the handler to [`report_internal_errors`].
#[derive(Clone)]
struct InternalErrorDetail(String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorBody {
            error: ErrorCode { code: self.code },
        };
        let mut response = (self.status, Json(body)).into_response();
        if let Some(seconds) = self.retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        if let Some(detail) = self.internal_detail {
            response
                .extensions_mut()
                .insert(InternalErrorDetail(detail));
        }
        response
    }
}

/// Middleware: hands the detail of every internal error to
/// [`HttpConfig::on_internal_error`], so it reaches whoever runs the server
/// and never the client.
pub(crate) async fn report_internal_errors(
    State(config): State<Arc<HttpConfig>>,
    request: Request,
    next: Next,
) -> Response {
    let mut response = next.run(request).await;
    if let Some(InternalErrorDetail(detail)) = response.extensions_mut().remove() {
        (config.on_internal_error)(&detail);
    }
    response
}

/// Answer to a path no route has.
pub(crate) async fn route_not_found() -> ApiError {
    ApiError::not_found()
}

/// Answer to a method a known path does not have.
pub(crate) async fn method_not_allowed() -> ApiError {
    ApiError::method_not_allowed()
}
