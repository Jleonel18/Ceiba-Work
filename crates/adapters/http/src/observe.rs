//! The log of each request (E19-1, D64).
//!
//! Every request runs inside a `request` span, and leaves one line when it
//! is answered, with the names of the OpenTelemetry conventions:
//! `http.request.method`, `http.route` (the route's template, never the
//! real path, so no username is written), `http.response.status_code` and
//! `http.server.request.duration`, in seconds. A method OpenTelemetry does
//! not know is written `_OTHER`, with the original in
//! `http.request.method_original`. Every error response carries its stable
//! code in `ceiba.error.code`. A 4xx is not a failure of the server and is
//! logged as `info`, without `error.type`, as OpenTelemetry asks of server
//! spans; a 5xx is, and is logged as `error` with its detail and its code
//! in `error.type`.
//!
//! The security events OWASP asks to record are warnings of their own,
//! named in `event.name`; only they carry the client's address, which is
//! personal data. The account is named by its id (`user.id`), recorded in
//! the span by whoever learns it: the authentication of the request, or a
//! failed login.
//!
//! Bodies and headers are never logged.
//!
//! Each request gets its own identifier (E19-2): a UUID v7, written as 32
//! lowercase hexadecimal characters, which is a W3C `trace-id`. Every log
//! of the request carries it as `trace_id`, every response of the API in
//! `X-Request-Id`, and every error in its body. An identifier that comes
//! with the request (`X-Request-Id`, `traceparent`) is never taken, so
//! nobody outside can inject one.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::{MatchedPath, Request, State};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use ceiba_identity::domain::AccountId;
use tracing::Instrument;
use tracing::field::{self, display};

use crate::error::{InternalErrorDetail, ResponseCode, problem_body};
use crate::metrics::HttpMetrics;
use crate::routes::API_PREFIX;
use crate::throttle::ClientAddresses;

/// The field of the request span that names the account.
const USER_ID: &str = "user.id";

/// The header that gives every response the identifier of its request.
/// W3C Trace Context defines no response header; this is the usual one.
pub(crate) const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// The routes monitors call every few seconds, under [`API_PREFIX`]. A
/// success there is logged as `debug`, so they do not bury the rest; a
/// failure keeps the level of any other request (D65).
const PROBE_ROUTES: [&str; 3] = ["/health/live", "/health/ready", "/metrics"];

/// The identifier of one request (E19-2, D64): a UUID v7 as 32 lowercase
/// hexadecimal characters, without hyphens, a valid W3C `trace-id`.
pub(crate) struct RequestId(String);

impl RequestId {
    fn new() -> Self {
        Self(uuid::Uuid::now_v7().simple().to_string())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Middleware, the outermost of the router: the span and the log line of
/// every request, refused ones included.
///
/// These shared handles let it count unmatched/refused requests and update
/// the same registry the scrape handler reads.
#[derive(Clone)]
pub(crate) struct Observation {
    pub(crate) addresses: Arc<ClientAddresses>,
    pub(crate) metrics: Arc<HttpMetrics>,
}

pub(crate) async fn log_requests(
    State(observation): State<Observation>,
    request: Request,
    next: Next,
) -> Response {
    let _active = observation.metrics.start();
    let started = Instant::now();
    let known_method = known_method(request.method());
    // Recorded as a `&str`, which the log writes with `Debug`.
    let original_method = known_method
        .is_none()
        .then(|| request.method().as_str().to_owned());
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned());
    let client = observation.addresses.address_of(&request);
    // At `error` level, so its fields reach every line that passes the
    // filter, even with `CEIBA_LOG=error`.
    let request_id = RequestId::new();
    let span = tracing::error_span!(
        "request",
        trace_id = %request_id.as_str(),
        "user.id" = field::Empty
    );
    let mut response = next.run(request).instrument(span.clone()).await;
    if let Some(ResponseCode(code)) = response.extensions().get::<ResponseCode>().copied() {
        problem_body(&mut response, code, &request_id);
    }
    // Hexadecimal characters are always a valid header value.
    if let Ok(value) = HeaderValue::from_str(request_id.as_str()) {
        response.headers_mut().insert(REQUEST_ID_HEADER, value);
    }
    let seconds = started.elapsed().as_secs_f64();
    span.in_scope(|| {
        let status = response.status();
        observation.metrics.record(
            known_method.unwrap_or(OTHER_METHOD),
            route.as_deref(),
            status.as_u16(),
            seconds,
        );
        let code = response
            .extensions()
            .get::<ResponseCode>()
            .map(|code| code.0);
        if status.is_server_error() {
            let detail = response
                .extensions()
                .get::<InternalErrorDetail>()
                .map(|detail| detail.0.as_str());
            tracing::error!(
                http.request.method = known_method.unwrap_or(OTHER_METHOD),
                http.request.method_original = original_method.as_deref(),
                http.route = route.as_deref(),
                http.response.status_code = status.as_u16(),
                http.server.request.duration = seconds,
                "error.type" = code,
                ceiba.error.code = code,
                error.message = detail,
                "request failed"
            );
        } else if status.is_success() && is_probe_route(route.as_deref()) {
            tracing::debug!(
                http.request.method = known_method.unwrap_or(OTHER_METHOD),
                http.request.method_original = original_method.as_deref(),
                http.route = route.as_deref(),
                http.response.status_code = status.as_u16(),
                http.server.request.duration = seconds,
                ceiba.error.code = code,
                "request"
            );
        } else {
            tracing::info!(
                http.request.method = known_method.unwrap_or(OTHER_METHOD),
                http.request.method_original = original_method.as_deref(),
                http.route = route.as_deref(),
                http.response.status_code = status.as_u16(),
                http.server.request.duration = seconds,
                ceiba.error.code = code,
                "request"
            );
        }
        if let Some(name) = code.and_then(security_event) {
            log_security_event(name, status, client);
        }
    });
    response
}

fn is_probe_route(route: Option<&str>) -> bool {
    route
        .and_then(|route| route.strip_prefix(API_PREFIX))
        .is_some_and(|route| PROBE_ROUTES.contains(&route))
}

/// What OpenTelemetry writes for a method it does not know.
const OTHER_METHOD: &str = "_OTHER";

/// The method's name if it is one of HTTP's own (RFC 9110 and `PATCH`),
/// so that a made-up method never adds a value to `http.request.method`.
fn known_method(method: &Method) -> Option<&'static str> {
    const KNOWN: [&str; 9] = [
        "GET", "HEAD", "POST", "PUT", "DELETE", "CONNECT", "OPTIONS", "TRACE", "PATCH",
    ];
    KNOWN.into_iter().find(|known| *known == method.as_str())
}

/// The security event an error code is, if it is one (OWASP: failed
/// logins, refused authorizations, limits and cross-site requests).
fn security_event(code: &'static str) -> Option<&'static str> {
    match code {
        "invalid_credentials" => Some("login_failed"),
        "too_many_attempts" | "too_many_requests" | "server_busy" | "not_allowed"
        | "cross_site_request" => Some(code),
        "invalid_metrics_token" => Some("metrics_token_refused"),
        "invalid_access_token" => Some("access_token_refused"),
        _ => None,
    }
}

fn log_security_event(name: &'static str, status: StatusCode, client: Option<IpAddr>) {
    tracing::warn!(
        event.name = name,
        http.response.status_code = status.as_u16(),
        client.address = client.map(display),
        "security event"
    );
}

/// Names the account of the request in its span, for every line logged
/// after (D64).
pub(crate) fn record_account(account: AccountId) {
    tracing::Span::current().record(USER_ID, display(account.as_id()));
}
