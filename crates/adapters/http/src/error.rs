use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::observe::RequestId;

/// The one error response of the adapter: a status and a stable code, in
/// the format of RFC 9457 (D64), with no human text. The user interface
/// chooses the words in each person's language (E13-5).
///
/// The body also says the identifier of the request, which only the
/// outermost layer knows: this response carries its code in its
/// extensions, and that layer writes the body ([`problem_body`]).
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
    /// What went wrong inside, for a 5xx only. It never reaches the
    /// response: the log of the request writes it (`observe`, D64).
    internal_detail: Option<String>,
    /// Sent as `Cache-Control: no-store`: an answer about the state of this
    /// instance right now, which no cache may keep (D65).
    no_store: bool,
    /// Ask the caller to authenticate with a bearer token (RFC 6750).
    bearer_challenge: bool,
    /// Where a query does not fit (E8-1), only for the caller's answer.
    place: Option<ProblemPlace>,
}

impl ApiError {
    pub(crate) fn new(status: StatusCode, code: &'static str) -> Self {
        Self {
            status,
            code,
            retry_after: None,
            internal_detail: None,
            no_store: false,
            bearer_challenge: false,
            place: None,
        }
    }

    /// Says where a query does not fit (E8-1): the character, counted from
    /// 0, and the word there. The word is what the caller typed, so it goes
    /// back to them and never to a log.
    pub(crate) fn pointing_at(self, position: Option<usize>, term: Option<String>) -> Self {
        Self {
            place: Some(ProblemPlace { position, term }),
            ..self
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

    /// Storage cannot answer the readiness probe (D65); its detail is only
    /// for the request log, never the response.
    pub(crate) fn storage_unavailable(detail: impl Into<String>) -> Self {
        Self {
            internal_detail: Some(detail.into()),
            no_store: true,
            ..Self::new(StatusCode::SERVICE_UNAVAILABLE, "storage_unavailable")
        }
    }

    /// The stable code, for an answer that carries one per item (E8-4).
    pub(crate) fn code(&self) -> &'static str {
        self.code
    }

    pub(crate) fn malformed_request() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "malformed_request")
    }

    pub(crate) fn invalid_session() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "invalid_session")
    }

    /// The caller did not present the metrics bearer token (D65).
    pub(crate) fn invalid_metrics_token() -> Self {
        Self {
            bearer_challenge: true,
            ..Self::new(StatusCode::UNAUTHORIZED, "invalid_metrics_token")
        }
    }

    /// No personal token, or one that does not work (E1-12): revoked,
    /// expired, of someone who left. Which one is not said.
    pub(crate) fn invalid_access_token() -> Self {
        Self {
            bearer_challenge: true,
            ..Self::new(StatusCode::UNAUTHORIZED, "invalid_access_token")
        }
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

/// An error in the format of RFC 9457, Problem Details for HTTP APIs:
/// `{"type":"about:blank","title":"Conflict","status":409,"code":"username_taken","request_id":"0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"}`.
/// `code` and `request_id` are extension members. With `about:blank` the
/// title is the status's standard phrase; there is no `detail`, because
/// the interface chooses the words and the RFC warns against
/// implementation details.
#[derive(Serialize)]
struct Problem<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    title: &'static str,
    status: u16,
    code: &'static str,
    request_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    term: Option<&'a str>,
}

/// The media type of RFC 9457.
const PROBLEM_JSON: &str = "application/problem+json";

/// Writes the body of an error response, with the identifier of its
/// request. Called by the outermost layer on every response that carries a
/// [`ResponseCode`].
pub(crate) fn problem_body(response: &mut Response, code: &'static str, request_id: &RequestId) {
    let status = response.status();
    let place = response.extensions_mut().remove::<ProblemPlace>();
    let problem = Problem {
        kind: "about:blank",
        title: status.canonical_reason().unwrap_or(""),
        status: status.as_u16(),
        code,
        request_id: request_id.as_str(),
        position: place.as_ref().and_then(|place| place.position),
        term: place.as_ref().and_then(|place| place.term.as_deref()),
    };
    let body = Json(problem).into_response().into_body();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(PROBLEM_JSON));
    response.headers_mut().remove(header::CONTENT_LENGTH);
    *response.body_mut() = body;
}

/// The position and the word of a query error, carried in the extensions of
/// the response to [`problem_body`].
#[derive(Clone)]
struct ProblemPlace {
    position: Option<usize>,
    term: Option<String>,
}

/// Without the word: it is what the caller typed.
impl std::fmt::Debug for ProblemPlace {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProblemPlace")
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

/// The detail of a 500, carried in the extensions of the response (never
/// sent) from the handler to the log of the request (`observe`).
#[derive(Clone)]
pub(crate) struct InternalErrorDetail(pub(crate) String);

/// The stable code of an error response, carried in its extensions for the
/// log of the request (`ceiba.error.code`, D64) and for the layer that
/// writes its body ([`problem_body`]).
#[derive(Clone, Copy)]
pub(crate) struct ResponseCode(pub(crate) &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // The body is written by the outermost layer, which knows the
        // identifier of the request.
        let mut response = self.status.into_response();
        response.extensions_mut().insert(ResponseCode(self.code));
        if let Some(seconds) = self.retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        if self.no_store {
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        }
        if self.bearer_challenge {
            response
                .headers_mut()
                .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        if let Some(place) = self.place {
            response.extensions_mut().insert(place);
        }
        if let Some(detail) = self.internal_detail {
            response
                .extensions_mut()
                .insert(InternalErrorDetail(detail));
        }
        response
    }
}

/// Answer to a path no route has.
pub(crate) async fn route_not_found() -> ApiError {
    ApiError::not_found()
}

/// Answer to a method a known path does not have.
pub(crate) async fn method_not_allowed() -> ApiError {
    ApiError::method_not_allowed()
}
