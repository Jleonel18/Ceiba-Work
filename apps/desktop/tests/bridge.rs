#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::routing::get;
use ceiba_desktop::{app::desktop_router, bridge, plugins::Programs};
use ceiba_plugin_programs::Source;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{DeliveryWaker, LogFilter, LogFormat, WebInterface, log_subscriber};
use http::header::{CONTENT_TYPE, HOST, ORIGIN};
use http::{Method, Request, Response, StatusCode};
use serde_json::{Value, json};
use tempfile::TempDir;
use tracing::instrument::WithSubscriber;

struct TestApp {
    _directory: TempDir,
    storage: SqliteStorage,
    router: Router,
}

impl TestApp {
    async fn open() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let web_dir = directory.path().join("web");
        std::fs::create_dir(&web_dir).unwrap();
        std::fs::write(
            web_dir.join("index.html"),
            "<!doctype html><script src=\"/app.js\"></script>",
        )
        .unwrap();
        std::fs::write(web_dir.join("app.js"), "window.appLoaded = true;").unwrap();
        let storage = SqliteStorage::open(&directory.path().join("ceiba.db"))
            .await
            .unwrap();
        let interface = WebInterface::open(&web_dir).unwrap();
        let router = desktop_router(
            &storage,
            DeliveryWaker::new(),
            Programs::new(
                &directory.path().join("plugins"),
                Source::release("0.0.0"),
            ),
            Default::default(),
            interface,
        );
        Self {
            _directory: directory,
            storage,
            router,
        }
    }

    async fn close(self) {
        let Self {
            _directory,
            storage,
            router,
        } = self;
        drop(router);
        storage.close().await;
        drop(_directory);
    }
}

fn request(
    method: Method,
    uri: &str,
    origin: Option<&str>,
    host: Option<&str>,
    body: &str,
) -> Request<Vec<u8>> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(CONTENT_TYPE, "application/json");
    if let Some(origin) = origin {
        builder = builder.header(ORIGIN, origin);
    }
    if let Some(host) = host {
        builder = builder.header(HOST, host);
    }
    builder.body(body.as_bytes().to_vec()).unwrap()
}

/// Sends a webview request the way the desktop does (`bridge::handle`).
async fn send(app: &Router, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    bridge::handle(app.clone(), request).await
}

/// What a test's logs wrote (D64).
#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<u8>>>);

impl Logged {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl std::io::Write for Logged {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'writer> tracing_subscriber::fmt::MakeWriter<'writer> for Logged {
    type Writer = Self;

    fn make_writer(&'writer self) -> Self::Writer {
        self.clone()
    }
}

fn workspace_request(uri: &str, origin: Option<&str>, host: Option<&str>) -> Request<Vec<u8>> {
    request(
        Method::POST,
        uri,
        origin,
        host,
        &json!({
            "username": "ana",
            "organization_name": "Ceiba local",
        })
        .to_string(),
    )
}

#[cfg(not(windows))]
#[tokio::test]
async fn ceiba_origin_opens_the_workspace_and_reads_the_local_account() {
    let app = TestApp::open().await;
    let response = send(
        &app.router,
        workspace_request(
            "ceiba://localhost/api/v1/workspace",
            Some("ceiba://localhost"),
            None,
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(
        response.headers()["access-control-allow-origin"],
        "ceiba://localhost"
    );

    let response = send(
        &app.router,
        request(Method::GET, "/api/v1/me", None, None, ""),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let me: Value = serde_json::from_slice(response.body()).unwrap();
    assert!(me["email"].is_null(), "{me}");
    app.close().await;
}

#[tokio::test]
async fn windows_origin_with_matching_host_opens_the_workspace() {
    let app = TestApp::open().await;
    let response = send(
        &app.router,
        workspace_request(
            "http://ceiba.localhost/api/v1/workspace",
            Some("http://ceiba.localhost"),
            Some("ceiba.localhost"),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    #[cfg(windows)]
    assert_eq!(
        response.headers()["access-control-allow-origin"],
        "http://ceiba.localhost"
    );
    app.close().await;
}

#[tokio::test]
async fn a_foreign_origin_is_rejected_as_a_cross_site_request() {
    let app = TestApp::open().await;
    let response = send(
        &app.router,
        workspace_request(
            "/api/v1/workspace",
            Some("https://evil.example"),
            Some("ceiba.localhost"),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body: Value = serde_json::from_slice(response.body()).unwrap();
    assert_eq!(body["code"], "cross_site_request");
    app.close().await;
}

#[tokio::test]
async fn a_post_without_origin_opens_the_workspace() {
    let app = TestApp::open().await;
    let response = send(
        &app.router,
        workspace_request("/api/v1/workspace", None, Some("ceiba.localhost")),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    app.close().await;
}

#[tokio::test]
async fn malformed_json_is_a_client_error_and_interface_responses_carry_csp() {
    let app = TestApp::open().await;
    let malformed = send(
        &app.router,
        request(
            Method::POST,
            "/api/v1/workspace",
            None,
            Some("ceiba.localhost"),
            "{not-json",
        ),
    )
    .await;
    assert!(
        malformed.status().is_client_error(),
        "{}",
        malformed.status()
    );
    assert_ne!(malformed.status(), StatusCode::INTERNAL_SERVER_ERROR);

    let script = send(&app.router, request(Method::GET, "/app.js", None, None, "")).await;
    assert_eq!(script.status(), StatusCode::OK);
    assert_eq!(script.body(), b"window.appLoaded = true;");
    assert!(script.headers().contains_key("content-security-policy"));

    let route = send(
        &app.router,
        request(Method::GET, "/tablero", None, None, ""),
    )
    .await;
    assert_eq!(route.status(), StatusCode::OK);
    assert_eq!(
        route.body(),
        b"<!doctype html><script src=\"/app.js\"></script>"
    );
    assert!(route.headers().contains_key("content-security-policy"));
    app.close().await;
}

#[test]
fn an_absolute_uri_reaches_axum_in_origin_form_with_its_host() {
    let request = bridge::to_axum_request(request(
        Method::GET,
        "ceiba://localhost/api/v1/me?view=all",
        None,
        None,
        "",
    ))
    .unwrap();
    assert_eq!(request.uri(), "/api/v1/me?view=all");
    assert!(request.uri().scheme().is_none());
    assert!(request.uri().authority().is_none());
    assert_eq!(request.headers()[HOST], "localhost");
}

#[test]
fn a_host_that_comes_with_the_request_is_kept() {
    let request = bridge::to_axum_request(request(
        Method::GET,
        "http://ceiba.localhost/api/v1/me",
        None,
        Some("other.localhost"),
        "",
    ))
    .unwrap();
    assert_eq!(request.uri(), "/api/v1/me");
    let hosts: Vec<_> = request.headers().get_all(HOST).iter().collect();
    assert_eq!(hosts, ["other.localhost"]);
}

#[test]
fn a_uri_without_a_path_becomes_the_root() {
    let request = bridge::to_axum_request(
        Request::builder()
            .uri("ceiba://localhost")
            .body(Vec::new())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(request.uri(), "/");
    assert_eq!(request.headers()[HOST], "localhost");
}

#[tokio::test]
async fn repeated_headers_and_the_body_travel_both_ways() {
    let request = Request::builder()
        .method(Method::POST)
        .uri("ceiba://localhost/api/v1/echo")
        .header("x-trace", "one")
        .header("x-trace", "two")
        .body(b"the body".to_vec())
        .unwrap();
    let request = bridge::to_axum_request(request).unwrap();
    let traces: Vec<_> = request.headers().get_all("x-trace").iter().collect();
    assert_eq!(traces, ["one", "two"]);
    assert_eq!(
        axum::body::to_bytes(request.into_body(), usize::MAX)
            .await
            .unwrap()
            .as_ref(),
        b"the body"
    );

    let response = axum::response::Response::builder()
        .status(StatusCode::CREATED)
        .header("vary", "origin")
        .header("vary", "cookie")
        .body(Body::from("answer"))
        .unwrap();
    let response = bridge::to_http_response(response).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let vary: Vec<_> = response.headers().get_all("vary").iter().collect();
    assert_eq!(vary, ["origin", "cookie"]);
    assert_eq!(response.body(), b"answer");
}

#[tokio::test]
async fn a_body_that_cannot_be_read_is_a_500_logged_as_an_error() {
    let router = Router::new().route(
        "/api/v1/broken",
        get(|| async {
            Body::from_stream(futures::stream::once(async {
                Err::<Vec<u8>, std::io::Error>(std::io::Error::other("disk gone"))
            }))
        }),
    );
    let logged = Logged::default();
    let subscriber = log_subscriber(
        LogFilter::from_variable(None).unwrap(),
        LogFormat::Text,
        logged.clone(),
    );
    let response = bridge::handle(
        router,
        request(
            Method::GET,
            "ceiba://localhost/api/v1/broken",
            None,
            None,
            "",
        ),
    )
    .with_subscriber(subscriber)
    .await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let logged = logged.text();
    assert_eq!(logged.lines().count(), 1, "{logged}");
    assert!(logged.contains("ERROR"), "{logged}");
    assert!(logged.contains("reading response body failed"), "{logged}");
}

#[test]
fn without_its_state_the_desktop_answers_503() {
    assert_eq!(
        bridge::unavailable().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

/// The whole way of a file attached to an issue in the desktop (E4-6, D82):
/// a binary body goes in, and what the person keeps has the same bytes and
/// the same name.
#[cfg(not(windows))]
#[tokio::test]
async fn an_attached_file_and_an_exported_one_are_kept_as_they_were() {
    const API: &str = "ceiba://localhost/api/v1";
    let app = TestApp::open().await;
    let delivery = ceiba_wiring::spawn_event_delivery(&app.storage, DeliveryWaker::new());
    let json = |response: Response<Vec<u8>>| -> Value {
        assert!(response.status().is_success(), "{}", response.status());
        serde_json::from_slice(response.body()).unwrap()
    };
    let post = |path: &str, body: &str| {
        let uri = format!("{API}{path}");
        request(Method::POST, &uri, Some("ceiba://localhost"), None, body)
    };
    let workspace = json(
        send(
            &app.router,
            workspace_request(&format!("{API}/workspace"), Some("ceiba://localhost"), None),
        )
        .await,
    );
    let organization = workspace["organization_id"].as_str().unwrap();
    let body = json!({ "name": "Taller", "key": "TAL", "template": "scrum", "language": "es" });
    let path = format!("/organizations/{organization}/projects");
    let project = json(send(&app.router, post(&path, &body.to_string())).await);
    let project = format!("{path}/{}", project["project_id"].as_str().unwrap());
    let body = json!({ "type": "task", "title": "Pagar" }).to_string();
    let path = format!("{project}/issues");
    // The workflow is prepared a moment later.
    let mut answer = send(&app.router, post(&path, &body)).await;
    for _ in 0..100 {
        if answer.status() == StatusCode::CREATED {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        answer = send(&app.router, post(&path, &body)).await;
    }
    let issue = json(answer);
    let files = format!("{path}/{}/attachments", issue["issue_id"].as_str().unwrap());
    let content = [0, 159, 146, 150, b'\n', 255];
    let mut attach = post(&format!("{files}?name=a%C3%B1o%201%3F.bin"), "");
    *attach.body_mut() = content.to_vec();
    let attached = json(send(&app.router, attach).await);
    let file = format!(
        "{API}{files}/{}",
        attached["attachment_id"].as_str().unwrap()
    );

    let kept = format!("{file}?download=1");
    let kept = ceiba_desktop::downloads::fetch(app.router.clone(), &kept);
    let kept = kept.await.unwrap();
    assert_eq!(kept.name, "año 1_.bin");
    assert_eq!(kept.content, content);
    let gone = format!("{API}{files}/0193a9a0-0000-7000-8000-000000000001?download=1");
    assert_eq!(
        ceiba_desktop::downloads::fetch(app.router.clone(), &gone).await,
        Err(StatusCode::NOT_FOUND)
    );

    // So is the file of an export (E8-5), with its byte order mark.
    let exported = format!("{API}{project}/export?q=&language=es&separator=semicolon");
    let exported = ceiba_desktop::downloads::fetch(app.router.clone(), &exported);
    let exported = exported.await.unwrap();
    assert_eq!(exported.name, "TAL.csv");
    assert!(
        exported
            .content
            .starts_with("\u{feff}Clave;Tipo;".as_bytes())
    );
    delivery.abort();
    let _ = delivery.await;
    app.close().await;
}
