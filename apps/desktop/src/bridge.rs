//! The bridge between the webview's `ceiba` protocol and the local API
//! (D63): each request of the window goes to the `axum::Router` as a
//! service, without a TCP port, and its response goes back whole.

use std::error::Error;
use std::fmt;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::response::Response;
use ceiba_http::InternalErrorHook;
use http::header::{CONTENT_TYPE, HOST, HeaderValue, InvalidHeaderValue};
use http::uri::{InvalidUriParts, PathAndQuery, Uri};
use http::{Request as HttpRequest, Response as HttpResponse, StatusCode};
use tower::ServiceExt;

/// Errors while turning a webview request into an origin-form HTTP request.
#[derive(Debug)]
pub enum BridgeRequestError {
    InvalidUri(InvalidUriParts),
    InvalidHost(InvalidHeaderValue),
}

impl fmt::Display for BridgeRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUri(error) => write!(formatter, "invalid request URI: {error}"),
            Self::InvalidHost(error) => write!(formatter, "invalid Host header: {error}"),
        }
    }
}

impl Error for BridgeRequestError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidUri(error) => Some(error),
            Self::InvalidHost(error) => Some(error),
        }
    }
}

/// Converts a webview request to the origin-form request expected by Axum.
/// An absolute URI's authority supplies `Host` only when the header is absent.
pub fn to_axum_request(request: HttpRequest<Vec<u8>>) -> Result<Request, BridgeRequestError> {
    let (mut parts, body) = request.into_parts();
    let authority = parts.uri.authority().cloned();
    let mut uri_parts = parts.uri.into_parts();
    uri_parts.scheme = None;
    uri_parts.authority = None;
    if uri_parts.path_and_query.is_none() {
        uri_parts.path_and_query = Some(PathAndQuery::from_static("/"));
    }
    parts.uri = Uri::from_parts(uri_parts).map_err(BridgeRequestError::InvalidUri)?;
    if !parts.headers.contains_key(HOST)
        && let Some(authority) = authority
    {
        let host = HeaderValue::from_bytes(authority.as_str().as_bytes())
            .map_err(BridgeRequestError::InvalidHost)?;
        parts.headers.insert(HOST, host);
    }
    Ok(Request::from_parts(parts, Body::from(body)))
}

/// Collects an Axum response body for the desktop protocol responder.
pub async fn to_http_response(response: Response) -> Result<HttpResponse<Vec<u8>>, axum::Error> {
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await?.to_vec();
    Ok(HttpResponse::from_parts(parts, body))
}

/// Answers one request of the webview with the router. A request that
/// cannot become an HTTP request is a 400; a response whose body cannot be
/// read is a 500, reported through `on_error` like any internal error.
pub async fn handle(
    router: Router,
    request: HttpRequest<Vec<u8>>,
    on_error: &InternalErrorHook,
) -> HttpResponse<Vec<u8>> {
    let request = match to_axum_request(request) {
        Ok(request) => request,
        Err(error) => {
            on_error(&format!("invalid protocol request: {error}"));
            return plain(StatusCode::BAD_REQUEST, "bad request");
        }
    };
    let response = match router.oneshot(request).await {
        Ok(response) => response,
        Err(never) => match never {},
    };
    match to_http_response(response).await {
        Ok(response) => response,
        Err(error) => {
            on_error(&format!("reading response body: {error}"));
            plain(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
        }
    }
}

/// The answer while the desktop is not ready to serve: its state is not
/// registered yet, or no longer.
pub fn unavailable() -> HttpResponse<Vec<u8>> {
    plain(StatusCode::SERVICE_UNAVAILABLE, "service unavailable")
}

fn plain(status: StatusCode, body: &str) -> HttpResponse<Vec<u8>> {
    let mut response = HttpResponse::new(body.as_bytes().to_vec());
    *response.status_mut() = status;
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}
