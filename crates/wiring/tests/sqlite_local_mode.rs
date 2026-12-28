#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use ceiba_http::HttpConfig;
use ceiba_integration::{PROJECT_WRITERS, WORKFLOW_FROM_TEMPLATE};
use ceiba_kernel::{Clock, EventInbox, Subscription, SystemClock};
use ceiba_projects::domain::ProjectEvent;
use ceiba_storage_sql::postgres::PostgresStorage;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{
    BuiltIn, DeliveryWaker, Engine, GitHubSettings, LogFilter, LogFormat, Ports, WebInterface,
    local_router, log_subscriber, spawn_event_delivery,
};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn send(
    app: &axum::Router,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "ceiba.local")
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, body)
}

fn assert_engine<E: Engine>() {}

/// Waits until `subscription` has no project event left to handle. A
/// failed event is not pending while it waits to be retried, so the
/// caller must also check that delivery reported no error.
async fn wait_until_delivered(storage: &SqliteStorage, subscription: Subscription) {
    let inbox = storage.event_inbox();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let pending =
                EventInbox::<ProjectEvent>::pending(&inbox, subscription, 1, SystemClock.now())
                    .await
                    .unwrap();
            if pending.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{} should deliver within five seconds", subscription.name));
}

#[test]
fn both_storage_engines_use_the_same_generic_wiring() {
    assert_engine::<SqliteStorage>();
    assert_engine::<PostgresStorage>();
}

/// The errors the logs write, kept for the test to read: the subscriber of
/// the whole test process, at `error` (D64).
#[derive(Clone, Default)]
struct LoggedErrors(Arc<Mutex<Vec<u8>>>);

impl LoggedErrors {
    fn install() -> Self {
        let errors = Self::default();
        let filter = LogFilter::from_variable(Some("error")).unwrap();
        tracing::subscriber::set_global_default(log_subscriber(
            filter,
            LogFormat::Text,
            errors.clone(),
        ))
        .unwrap();
        errors
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl std::io::Write for LoggedErrors {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'writer> tracing_subscriber::fmt::MakeWriter<'writer> for LoggedErrors {
    type Writer = Self;

    fn make_writer(&'writer self) -> Self::Writer {
        self.clone()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn local_mode_composes_sqlite_http_and_event_delivery() {
    let directory = tempfile::tempdir().unwrap();
    let storage = SqliteStorage::open(&directory.path().join("ceiba.db"))
        .await
        .unwrap();
    let waker = DeliveryWaker::new();
    let errors = LoggedErrors::install();
    let delivery = spawn_event_delivery(&storage, waker.clone());
    let app = ceiba_http::router(
        Arc::new(Ports::new(&storage, waker, BuiltIn::default())),
        HttpConfig {
            local_mode: true,
            ..HttpConfig::default()
        },
    );

    let (status, workspace) = send(
        &app,
        Method::POST,
        "/api/v1/workspace",
        Some(json!({
            "username": "ana",
            "organization_name": "Ceiba local",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{workspace}");
    let organization = workspace["organization_id"].as_str().unwrap();

    let (status, project) = send(
        &app,
        Method::POST,
        &format!("/api/v1/organizations/{organization}/projects"),
        Some(json!({
            "name": "Local project",
            "key": "LOC",
            "template": "scrum",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project = project["project_id"].as_str().unwrap();
    let workflow_path = format!("/api/v1/organizations/{organization}/projects/{project}/workflow");

    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let (status, _) = send(&app, Method::GET, &workflow_path, None).await;
            if status == StatusCode::OK {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the project workflow should be prepared within five seconds");

    let (status, issue) = send(
        &app,
        Method::POST,
        &format!("/api/v1/organizations/{organization}/projects/{project}/issues"),
        Some(json!({ "type": "task", "title": "Local issue" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{issue}");

    // Issues' copy of the writers (D46), asked through the reserved pool:
    // creating the issue does not need it, so wait for it on its own.
    wait_until_delivered(&storage, WORKFLOW_FROM_TEMPLATE).await;
    wait_until_delivered(&storage, PROJECT_WRITERS).await;
    let reported = errors.text();
    assert!(reported.is_empty(), "delivery reported errors: {reported}");

    let (status, me) = send(&app, Method::GET, "/api/v1/me", None).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert!(me["email"].is_null(), "{me}");

    delivery.abort();
    storage.close().await;
}

/// The webview asks through the app's own protocol: whatever it says it
/// takes, a file goes whole and uncompressed (D67).
#[tokio::test]
async fn the_local_mode_sends_the_files_whole() {
    let folder = tempfile::tempdir().unwrap();
    let page = "<!DOCTYPE html><html><body>Ceiba</body></html>".repeat(100);
    std::fs::write(folder.path().join("index.html"), &page).unwrap();
    let storage = SqliteStorage::open(&folder.path().join("ceiba.db"))
        .await
        .unwrap();
    let router = local_router(
        &storage,
        DeliveryWaker::new(),
        BuiltIn::default(),
        GitHubSettings::default(),
        WebInterface::open(folder.path()).unwrap(),
        vec!["ceiba://localhost".to_owned()],
    );
    let mut etag = "*".to_owned();
    for _ in 0..2 {
        let request = Request::get("/")
            .header("accept-encoding", "gzip")
            .header("if-none-match", &etag)
            .body(Body::empty())
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(!response.headers().contains_key("content-encoding"));
        etag = response.headers()["etag"].to_str().unwrap().to_owned();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body, page.as_bytes());
    }
    storage.close().await;
}
