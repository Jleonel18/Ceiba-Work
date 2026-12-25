//! What any route answers before its handler runs: unknown paths, wrong
//! methods and writes from other sites, all in the standard error format
//! (RFC 9457, D64).

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[allow(dead_code)]
#[path = "bdd/support.rs"]
mod support;

use std::sync::Arc;

use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, HOST, ORIGIN, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use ceiba_http::HttpConfig;
use serde_json::{Value, json};
use support::TestPorts;
use tower::ServiceExt;

async fn send(request: Request<Body>, config: HttpConfig) -> (StatusCode, Value) {
    let app = ceiba_http::router(Arc::new(TestPorts::default()), config);
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let mut body: Value = serde_json::from_slice(&bytes).unwrap();
    // The identifier changes with every request: it must be the one of the
    // header, and the rest of the body is compared whole.
    if let Some(object) = body.as_object_mut() {
        let id = object.remove("request_id");
        assert_eq!(id.as_ref().and_then(Value::as_str), request_id.as_deref());
    }
    (status, body)
}

/// An error in the format of RFC 9457, without its `request_id`.
fn problem(status: StatusCode, code: &str) -> (StatusCode, Value) {
    (
        status,
        json!({
            "type": "about:blank",
            "title": status.canonical_reason().unwrap(),
            "status": status.as_u16(),
            "code": code,
        }),
    )
}

fn request(method: Method, path: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(path)
        .header(HOST, "ceiba.example")
}

#[tokio::test]
async fn an_unknown_path_is_not_found() {
    for path in ["/api/v1/no-existe", "/api/v2/me", "/"] {
        let request = request(Method::GET, path).body(Body::empty()).unwrap();
        let answer = send(request, HttpConfig::default()).await;
        assert_eq!(
            answer,
            problem(StatusCode::NOT_FOUND, "not_found"),
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_known_path_with_another_method_is_not_allowed() {
    let request = request(Method::PATCH, "/api/v1/me")
        .body(Body::empty())
        .unwrap();
    let answer = send(request, HttpConfig::default()).await;
    assert_eq!(
        answer,
        problem(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed")
    );
}

#[tokio::test]
async fn a_body_of_another_content_type_is_malformed() {
    let request = request(Method::POST, "/api/v1/sessions")
        .header(CONTENT_TYPE, "text/plain")
        .body(Body::from(r#"{"username":"ana","password":"x"}"#))
        .unwrap();
    let answer = send(request, HttpConfig::default()).await;
    assert_eq!(
        answer,
        problem(StatusCode::BAD_REQUEST, "malformed_request")
    );
}

#[tokio::test]
async fn a_body_with_a_missing_field_is_malformed() {
    let request = request(Method::POST, "/api/v1/sessions")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"username":"ana"}"#))
        .unwrap();
    let answer = send(request, HttpConfig::default()).await;
    assert_eq!(
        answer,
        problem(StatusCode::BAD_REQUEST, "malformed_request")
    );
}

#[tokio::test]
async fn a_write_from_another_site_is_refused_even_without_a_session() {
    let request = request(Method::POST, "/api/v1/organizations")
        .header(ORIGIN, "https://sitio-ajeno.example")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let answer = send(request, HttpConfig::default()).await;
    assert_eq!(answer, problem(StatusCode::FORBIDDEN, "cross_site_request"));
}

#[tokio::test]
async fn a_write_from_an_allowed_origin_reaches_its_handler() {
    let config = HttpConfig {
        allowed_origins: vec!["http://localhost:3000".to_owned()],
        ..HttpConfig::default()
    };
    let request = request(Method::POST, "/api/v1/sessions")
        .header(ORIGIN, "http://localhost:3000")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"username":"ana","password":"x"}"#))
        .unwrap();
    let answer = send(request, config).await;
    assert_eq!(
        answer,
        problem(StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
}

#[tokio::test]
async fn closing_the_current_session_without_a_working_cookie_still_succeeds() {
    let cookies = [None, Some("ceiba_session=made-up-token")];
    for cookie in cookies {
        let mut builder = request(Method::DELETE, "/api/v1/sessions/current");
        if let Some(cookie) = cookie {
            builder = builder.header(COOKIE, cookie);
        }
        let app = ceiba_http::router(Arc::new(TestPorts::default()), HttpConfig::default());
        let response = app
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT, "{cookie:?}");
        let set_cookie = response
            .headers()
            .get(SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(set_cookie.contains("Max-Age=0"), "{set_cookie}");
    }
}

/// Sends `request` to `app` and gives the status and `Retry-After`.
async fn status_of(app: &axum::Router, request: Request<Body>) -> (StatusCode, Option<String>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let retry_after = response
        .headers()
        .get("retry-after")
        .map(|value| value.to_str().unwrap().to_owned());
    (response.status(), retry_after)
}

fn malformed_log_in() -> Request<Body> {
    request(Method::POST, "/api/v1/sessions")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from("{"))
        .unwrap()
}

#[tokio::test]
async fn every_request_without_session_spends_the_budget_even_a_malformed_one() {
    // These requests carry no connection address, so they share the one
    // budget of unknown addresses: a missing address is never unlimited.
    let config = HttpConfig {
        requests_per_minute_without_session: 3,
        ..HttpConfig::default()
    };
    let app = ceiba_http::router(Arc::new(TestPorts::default()), config);
    for _ in 0..3 {
        let answer = status_of(&app, malformed_log_in()).await;
        assert_eq!(answer.0, StatusCode::BAD_REQUEST);
    }
    // Refused before its body is read: not a 413, not a 400.
    let too_large = request(Method::POST, "/api/v1/organizations")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(vec![b' '; 100_000]))
        .unwrap();
    assert_eq!(
        status_of(&app, too_large).await,
        (StatusCode::TOO_MANY_REQUESTS, Some("60".to_owned()))
    );
}

#[tokio::test]
async fn the_same_path_with_session_does_not_spend_the_budget() {
    let config = HttpConfig {
        requests_per_minute_without_session: 1,
        ..HttpConfig::default()
    };
    let app = ceiba_http::router(Arc::new(TestPorts::default()), config);
    for _ in 0..5 {
        let list = request(Method::GET, "/api/v1/sessions")
            .body(Body::empty())
            .unwrap();
        assert_eq!(status_of(&app, list).await.0, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(
        status_of(&app, malformed_log_in()).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn a_body_over_64_kib_is_payload_too_large() {
    let app = ceiba_http::router(Arc::new(TestPorts::default()), HttpConfig::default());
    let too_large = request(Method::PUT, "/api/v1/account/password")
        .header(CONTENT_TYPE, "application/json")
        .header(COOKIE, "ceiba_session=made-up-token")
        .body(Body::from(vec![b' '; 100_000]))
        .unwrap();
    // A route with session checks the session before it reads the body.
    assert_eq!(status_of(&app, too_large).await.0, StatusCode::UNAUTHORIZED);
    let response = send(
        request(Method::POST, "/api/v1/sessions")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(vec![b' '; 64 * 1024 + 1]))
            .unwrap(),
        HttpConfig::default(),
    )
    .await;
    assert_eq!(
        response,
        problem(StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large")
    );
}

#[tokio::test]
async fn every_write_of_projects_from_another_site_is_refused() {
    let org = "0196f9a2-7c1e-7d3a-9b2f-4c5d6e7f8a9b";
    let base = format!("/api/v1/organizations/{org}/projects");
    let account = "0196f9a2-7c1e-7d3a-9b2f-4c5d6e7f8a9c";
    let writes = [
        (Method::POST, base.clone()),
        (Method::POST, format!("{base}/{org}/members")),
        (Method::PUT, format!("{base}/{org}/members/{account}")),
        (Method::DELETE, format!("{base}/{org}/members/{account}")),
        (Method::POST, format!("{base}/{org}/issues/changes")),
        (Method::POST, format!("{base}/{org}/issues/deletions")),
    ];
    for (method, path) in writes {
        let request = request(method.clone(), &path)
            .header(ORIGIN, "https://other.example")
            .header(COOKIE, "ceiba_session=made-up-token")
            .body(Body::empty())
            .unwrap();
        let answer = send(request, HttpConfig::default()).await;
        assert_eq!(
            answer,
            problem(StatusCode::FORBIDDEN, "cross_site_request"),
            "{method} {path}"
        );
    }
}
