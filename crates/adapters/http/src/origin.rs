//! Requests from pages of other origins (D27).
//!
//! - Writes from another site's page are refused. `SameSite=Strict` already
//!   keeps the browser from sending the session cookie with them; this is
//!   the second lock, and it also covers the requests that need no session.
//! - The origins of `allowed_origins` get CORS: the browser lets their pages
//!   read the answers, with the session cookie, and asks first (preflight)
//!   before a write with a JSON body. Any other origin gets no CORS header,
//!   so its pages cannot read anything. The cookie still only travels
//!   between pages of the same site (`SameSite=Strict`).

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::config::HttpConfig;
use crate::error::ApiError;

/// Middleware, before anything else runs: a request that may change
/// something and comes from a page of another origin is answered 403
/// `cross_site_request`.
pub(crate) async fn reject_cross_site(
    State(config): State<Arc<HttpConfig>>,
    request: Request,
    next: Next,
) -> Response {
    // Decided in its own scope: the body is not `Sync`, so no reference to
    // the request may live across the `await` below.
    let cross_site = {
        let headers = request.headers();
        let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
        is_cross_site(
            request.method(),
            text(header::ORIGIN),
            text(header::HOST),
            &config.allowed_origins,
        )
    };
    if cross_site {
        return ApiError::cross_site_request().into_response();
    }
    // The origin, only when it is one of the allowed ones: the answer may
    // then name it. Taken as the browser sent it, since CORS compares it
    // byte for byte.
    let allowed = request
        .headers()
        .get(header::ORIGIN)
        .filter(|origin| {
            origin
                .to_str()
                .is_ok_and(|origin| is_allowed(origin, &config.allowed_origins))
        })
        .cloned();
    let Some(origin) = allowed else {
        return next.run(request).await;
    };
    if request.method() == Method::OPTIONS
        && request
            .headers()
            .contains_key(header::ACCESS_CONTROL_REQUEST_METHOD)
    {
        // A preflight is answered here: no route takes `OPTIONS`.
        let mut response = StatusCode::NO_CONTENT.into_response();
        let headers = response.headers_mut();
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static(ALLOWED_METHODS),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("content-type"),
        );
        headers.insert(
            header::ACCESS_CONTROL_MAX_AGE,
            HeaderValue::from_static("600"),
        );
        allow_reading(&mut response, origin);
        return response;
    }
    let mut response = next.run(request).await;
    allow_reading(&mut response, origin);
    response
}

/// The methods of the API, for a preflight.
const ALLOWED_METHODS: &str = "GET, POST, PUT, DELETE";

/// Lets the page of `origin` read the answer, with the session cookie. The
/// answer depends on the origin, so a cache must keep one per origin.
/// `Retry-After` is not one of the headers a page may read by default, and
/// the limits of E1-11 put in it how long to wait.
fn allow_reading(response: &mut Response, origin: HeaderValue) {
    let headers = response.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
        HeaderValue::from_static("true"),
    );
    headers.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("retry-after, x-request-id"),
    );
    headers.append(header::VARY, HeaderValue::from_static("origin"));
}

/// Whether `origin` is one of `allowed_origins`, compared as origins.
fn is_allowed(origin: &str, allowed_origins: &[String]) -> bool {
    let origin = canonical(origin);
    allowed_origins
        .iter()
        .any(|allowed| canonical(allowed) == origin)
}

/// Whether the request is a write from a page of another origin.
///
/// Only writes count: `GET`, `HEAD` and `OPTIONS` change nothing. A request
/// with no `Origin` is not a browser's cross-site write (browsers always
/// send it on those), so it passes: other clients do not send it. The
/// server's own origin is the one whose host and port are in `Host`.
pub(crate) fn is_cross_site(
    method: &Method,
    origin: Option<&str>,
    host: Option<&str>,
    allowed_origins: &[String],
) -> bool {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return false;
    }
    let Some(origin) = origin else {
        return false;
    };
    if is_allowed(origin, allowed_origins) {
        return false;
    }
    let origin = canonical(origin);
    !host.is_some_and(|host| is_same_host(&origin, host))
}

/// An origin as compared with the allowed ones: lowercase, without a
/// trailing `/` and without the default port of its scheme, so
/// `HTTPS://UI.example:443/` and `https://ui.example` are the same origin.
fn canonical(origin: &str) -> String {
    let origin = origin.trim_end_matches('/').to_ascii_lowercase();
    let default_port = if origin.starts_with("https://") {
        ":443"
    } else if origin.starts_with("http://") {
        ":80"
    } else {
        return origin;
    };
    match origin.strip_suffix(default_port) {
        Some(without) => without.to_owned(),
        None => origin,
    }
}

/// Whether `origin` (`scheme://host[:port]`) names the host and port of
/// `host` (the `Host` header). A default port may be written or left out on
/// either side. An opaque origin (`null`) never matches.
fn is_same_host(origin: &str, host: &str) -> bool {
    let Some((scheme, authority)) = origin.split_once("://") else {
        return false;
    };
    let default_port = match scheme.to_ascii_lowercase().as_str() {
        "https" => ":443",
        "http" => ":80",
        _ => return false,
    };
    let without_default = |text: &str| {
        text.strip_suffix(default_port)
            .unwrap_or(text)
            .to_ascii_lowercase()
    };
    without_default(authority) == without_default(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: Option<&str> = Some("ceiba.example");

    fn cross_site(method: Method, origin: Option<&str>, host: Option<&str>) -> bool {
        is_cross_site(&method, origin, host, &[])
    }

    #[test]
    fn reads_are_never_cross_site_writes() {
        for method in [Method::GET, Method::HEAD, Method::OPTIONS] {
            assert!(!cross_site(method, Some("https://other.example"), HOST));
        }
    }

    #[test]
    fn a_write_from_another_site_is_rejected() {
        for method in [Method::POST, Method::PUT, Method::DELETE, Method::PATCH] {
            assert!(cross_site(method, Some("https://other.example"), HOST));
        }
    }

    #[test]
    fn a_write_from_the_server_itself_passes() {
        assert!(!cross_site(
            Method::POST,
            Some("https://ceiba.example"),
            HOST
        ));
        assert!(!cross_site(
            Method::POST,
            Some("https://CEIBA.example/"),
            HOST
        ));
        assert!(!cross_site(
            Method::POST,
            Some("https://ceiba.example:443"),
            HOST
        ));
        assert!(!cross_site(
            Method::POST,
            Some("http://localhost:8080"),
            Some("localhost:8080")
        ));
    }

    #[test]
    fn another_port_is_another_origin() {
        assert!(cross_site(
            Method::POST,
            Some("http://localhost:3000"),
            Some("localhost:8080")
        ));
        assert!(cross_site(
            Method::POST,
            Some("https://ceiba.example:8443"),
            HOST
        ));
    }

    #[test]
    fn a_write_with_no_origin_passes() {
        assert!(!cross_site(Method::POST, None, HOST));
    }

    #[test]
    fn an_opaque_origin_or_no_host_is_cross_site() {
        assert!(cross_site(Method::POST, Some("null"), HOST));
        assert!(cross_site(
            Method::POST,
            Some("https://ceiba.example"),
            None
        ));
    }

    #[test]
    fn an_allowed_origin_matches_with_or_without_its_default_port() {
        for (allowed, sent) in [
            ("https://ui.example:443", "https://ui.example"),
            ("https://ui.example", "https://ui.example:443"),
            ("HTTP://UI.example:80", "http://ui.example"),
        ] {
            assert!(
                !is_cross_site(&Method::POST, Some(sent), HOST, &[allowed.to_owned()]),
                "{allowed:?} should let {sent:?} through"
            );
        }
        // A default port only counts for its own scheme.
        assert!(is_cross_site(
            &Method::POST,
            Some("https://ui.example"),
            HOST,
            &["https://ui.example:80".to_owned()]
        ));
        assert!(is_cross_site(
            &Method::POST,
            Some("http://ui.example"),
            HOST,
            &["https://ui.example".to_owned()]
        ));
    }

    #[test]
    fn allowed_origins_pass() {
        let allowed = vec!["http://localhost:3000".to_owned()];
        assert!(!is_cross_site(
            &Method::DELETE,
            Some("http://localhost:3000"),
            Some("localhost:8080"),
            &allowed
        ));
        assert!(is_cross_site(
            &Method::DELETE,
            Some("http://localhost:3001"),
            Some("localhost:8080"),
            &allowed
        ));
    }
}
