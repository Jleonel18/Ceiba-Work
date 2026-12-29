#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use ceiba_http::HttpConfig;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{
    BuiltIn, DeliveryWaker, LogFilter, LogFormat, Ports, log_subscriber, spawn_event_delivery,
};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tower::ServiceExt;

async fn send(
    app: &Router,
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

async fn expect_status(
    app: &Router,
    method: Method,
    path: &str,
    body: Option<Value>,
    expected: StatusCode,
) -> Value {
    let (status, response) = send(app, method, path, body).await;
    assert_eq!(status, expected, "{path}: {response}");
    response
}

fn field<'a>(body: &'a Value, name: &str) -> &'a str {
    body[name]
        .as_str()
        .unwrap_or_else(|| panic!("expected string field {name:?} in {body}"))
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

async fn open_app(path: &std::path::Path) -> (SqliteStorage, Router, JoinHandle<()>) {
    let storage = SqliteStorage::open(path).await.unwrap();
    let waker = DeliveryWaker::new();
    let delivery = spawn_event_delivery(&storage, waker.clone());
    let app = ceiba_http::router(
        Arc::new(Ports::new(&storage, waker, BuiltIn::default())),
        HttpConfig {
            local_mode: true,
            ..HttpConfig::default()
        },
    );
    (storage, app, delivery)
}

async fn close_app(storage: SqliteStorage, delivery: JoinHandle<()>) {
    delivery.abort();
    let _ = delivery.await;
    storage.close().await;
}

async fn wait_for_workflow(app: &Router, path: &str) -> Value {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let (status, body) = send(app, Method::GET, path, None).await;
            if status == StatusCode::OK
                && body["statuses"].as_array().is_some_and(|s| !s.is_empty())
            {
                break body;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the project workflow should be prepared within five seconds")
}

fn status_id(workflow: &Value, category: &str) -> String {
    workflow["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|status| status["category"] == json!(category))
        .unwrap_or_else(|| panic!("workflow has no {category:?} status: {workflow}"))["status_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn create_issue(app: &Router, path: &str, issue_type: &str, title: &str) -> Value {
    expect_status(
        app,
        Method::POST,
        path,
        Some(json!({ "type": issue_type, "title": title })),
        StatusCode::CREATED,
    )
    .await
}

async fn read_issues(app: &Router, path: &str) -> Vec<Value> {
    expect_status(app, Method::GET, path, None, StatusCode::OK).await["issues"]
        .as_array()
        .unwrap()
        .clone()
}

fn issue<'a>(issues: &'a [Value], key: &str) -> &'a Value {
    issues
        .iter()
        .find(|issue| issue["key"] == json!(key))
        .unwrap_or_else(|| panic!("issue {key:?} is missing from {issues:?}"))
}

fn issue_order(mut issues: Vec<Value>) -> Vec<String> {
    issues.sort_by(|left, right| {
        left["rank"]
            .as_str()
            .cmp(&right["rank"].as_str())
            .then(left["number"].as_u64().cmp(&right["number"].as_u64()))
    });
    issues
        .iter()
        .map(|issue| field(issue, "key").to_owned())
        .collect()
}

async fn wait_for_issue_in_sprint(
    app: &Router,
    issues_path: &str,
    issue_key: &str,
    sprint_id: &str,
) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let issues = read_issues(app, issues_path).await;
            if issue(&issues, issue_key)["sprint_id"] == json!(sprint_id) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the closed-sprint reaction should move the unfinished issue within five seconds");
}

#[tokio::test(flavor = "multi_thread")]
async fn local_mvp_journey_runs_on_sqlite_and_survives_reopening_the_database() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("ceiba.db");
    let errors = LoggedErrors::install();
    let (storage, app, delivery) = open_app(&database).await;

    let server = expect_status(&app, Method::GET, "/api/v1/server", None, StatusCode::OK).await;
    assert_eq!(server["mode"], "local");
    assert_eq!(server["open"], false);

    let workspace = expect_status(
        &app,
        Method::POST,
        "/api/v1/workspace",
        Some(json!({ "username": "ana", "organization_name": "Ceiba local" })),
        StatusCode::CREATED,
    )
    .await;
    let organization_id = field(&workspace, "organization_id").to_owned();
    let me = expect_status(&app, Method::GET, "/api/v1/me", None, StatusCode::OK).await;
    assert_eq!(me["username"], "ana");
    assert!(me["email"].is_null());

    let projects_path = format!("/api/v1/organizations/{organization_id}/projects");
    let project = expect_status(
        &app,
        Method::POST,
        &projects_path,
        Some(json!({ "name": "Local project", "key": "LOC", "template": "scrum" })),
        StatusCode::CREATED,
    )
    .await;
    let project_id = field(&project, "project_id").to_owned();
    let base = format!("{projects_path}/{project_id}");
    let workflow_path = format!("{base}/workflow");
    let workflow = wait_for_workflow(&app, &workflow_path).await;
    let todo = status_id(&workflow, "to_do");
    let in_progress = status_id(&workflow, "in_progress");
    let done = status_id(&workflow, "done");

    let issues_path = format!("{base}/issues");
    let completed = create_issue(&app, &issues_path, "task", "Complete work").await;
    let pending = create_issue(&app, &issues_path, "story", "Move to next sprint").await;
    let backlog_a = create_issue(&app, &issues_path, "bug", "Backlog item A").await;
    let backlog_b = create_issue(&app, &issues_path, "task", "Backlog item B").await;
    let completed_id = field(&completed, "issue_id").to_owned();
    let pending_id = field(&pending, "issue_id").to_owned();
    let backlog_a_id = field(&backlog_a, "issue_id").to_owned();
    let backlog_b_id = field(&backlog_b, "issue_id").to_owned();

    let sprints_path = format!("{base}/sprints");
    let sprint_one = expect_status(
        &app,
        Method::POST,
        &sprints_path,
        Some(json!({
            "name": "Sprint 1",
            "start_date": "2026-12-11",
            "end_date": "2026-12-25"
        })),
        StatusCode::CREATED,
    )
    .await;
    let sprint_two = expect_status(
        &app,
        Method::POST,
        &sprints_path,
        Some(json!({
            "name": "Sprint 2",
            "start_date": "2026-12-26",
            "end_date": "2027-01-08"
        })),
        StatusCode::CREATED,
    )
    .await;
    let sprint_one_id = field(&sprint_one, "sprint_id").to_owned();
    let sprint_two_id = field(&sprint_two, "sprint_id").to_owned();

    for (issue_id, title) in [
        (&completed_id, "Complete work"),
        (&pending_id, "Move to next sprint"),
    ] {
        expect_status(
            &app,
            Method::PUT,
            &format!("{issues_path}/{issue_id}"),
            Some(json!({ "revision": 1, "title": title, "sprint_id": sprint_one_id })),
            StatusCode::OK,
        )
        .await;
    }

    let start_one_path = format!("{sprints_path}/{sprint_one_id}/start");
    let started = expect_status(
        &app,
        Method::POST,
        &start_one_path,
        Some(json!({ "revision": 1 })),
        StatusCode::OK,
    )
    .await;
    assert_eq!(started["state"], "active");

    let completed_path = format!("{issues_path}/{completed_id}/status");
    expect_status(
        &app,
        Method::PUT,
        &completed_path,
        Some(json!({ "from": todo, "to": in_progress })),
        StatusCode::OK,
    )
    .await;
    expect_status(
        &app,
        Method::PUT,
        &completed_path,
        Some(json!({ "from": in_progress, "to": done })),
        StatusCode::OK,
    )
    .await;
    expect_status(
        &app,
        Method::PUT,
        &format!("{issues_path}/{pending_id}/status"),
        Some(json!({ "from": todo, "to": in_progress })),
        StatusCode::OK,
    )
    .await;

    let comments_path = format!("{issues_path}/{completed_id}/comments");
    let comment = expect_status(
        &app,
        Method::POST,
        &comments_path,
        Some(json!({ "body": "Persisted local comment" })),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(comment["body"], "Persisted local comment");

    expect_status(
        &app,
        Method::PUT,
        &format!("{issues_path}/{backlog_b_id}/rank"),
        Some(json!({ "before": backlog_a_id })),
        StatusCode::OK,
    )
    .await;
    let issues = read_issues(&app, &issues_path).await;
    let backlog = issues
        .iter()
        .filter(|issue| issue["sprint_id"].is_null())
        .cloned()
        .collect();
    assert_eq!(issue_order(backlog), ["LOC-4", "LOC-3"]);

    let close_path = format!("{sprints_path}/{sprint_one_id}/close");
    let closed = expect_status(
        &app,
        Method::POST,
        &close_path,
        Some(json!({ "revision": 2, "move_to": sprint_two_id })),
        StatusCode::OK,
    )
    .await;
    assert_eq!(closed["state"], "closed");
    assert_eq!(closed["revision"], 3);
    wait_for_issue_in_sprint(&app, &issues_path, "LOC-2", &sprint_two_id).await;

    let issues = read_issues(&app, &issues_path).await;
    let completed_issue = issue(&issues, "LOC-1");
    assert_eq!(completed_issue["status_id"], done);
    assert_eq!(completed_issue["sprint_id"], sprint_one_id);
    let pending_issue = issue(&issues, "LOC-2");
    assert_eq!(pending_issue["status_id"], in_progress);
    assert_eq!(pending_issue["sprint_id"], sprint_two_id);

    let start_two_path = format!("{sprints_path}/{sprint_two_id}/start");
    let started = expect_status(
        &app,
        Method::POST,
        &start_two_path,
        Some(json!({ "revision": 1 })),
        StatusCode::OK,
    )
    .await;
    assert_eq!(started["state"], "active");
    close_app(storage, delivery).await;

    let (storage, app, delivery) = open_app(&database).await;
    let me = expect_status(&app, Method::GET, "/api/v1/me", None, StatusCode::OK).await;
    assert_eq!(me["username"], "ana");
    let issues = read_issues(&app, &issues_path).await;
    assert_eq!(issue(&issues, "LOC-1")["sprint_id"], sprint_one_id);
    assert_eq!(issue(&issues, "LOC-2")["sprint_id"], sprint_two_id);
    assert_eq!(issue(&issues, "LOC-1")["status_id"], done);
    let comments = expect_status(&app, Method::GET, &comments_path, None, StatusCode::OK).await;
    assert_eq!(comments["comments"][0]["body"], "Persisted local comment");
    let sprints = expect_status(&app, Method::GET, &sprints_path, None, StatusCode::OK).await;
    let sprint_two = sprints["sprints"]
        .as_array()
        .unwrap()
        .iter()
        .find(|sprint| sprint["sprint_id"] == json!(sprint_two_id))
        .unwrap();
    assert_eq!(sprint_two["state"], "active");

    // What the modules left written, told as the activity of the project
    // (E10-2): the newest first, without the reordering of the backlog.
    let path = format!("{base}/activity?limit=5");
    let activity = expect_status(&app, Method::GET, &path, None, StatusCode::OK).await;
    let kinds: Vec<&str> = activity["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| field(entry, "kind"))
        .collect();
    assert_eq!(
        kinds,
        [
            "sprint_started",
            "issue_changed",
            "sprint_closed",
            "issue_commented",
            "issue_moved"
        ]
    );
    let moved = &activity["entries"][1];
    assert_eq!(moved["issue_number"], 2);
    assert_eq!(moved["field"], "sprint");
    assert_eq!(moved["old_value"], json!(sprint_one_id));
    assert_eq!(moved["new_value"], json!(sprint_two_id));
    assert_eq!(
        activity["entries"][4]["to"],
        workflow["statuses"][1]["name"]
    );
    assert!(activity["next"].is_string());

    // And counted in its reports (E10-1): what was unfinished left the
    // closed sprint and is what the open one started with.
    let path = format!("{base}/reports");
    let reports = expect_status(&app, Method::GET, &path, None, StatusCode::OK).await;
    assert_eq!(reports["burndown"]["sprint_id"], json!(sprint_two_id));
    assert_eq!(reports["burndown"]["steps"][0]["issues"], 1);
    let velocity = &reports["velocity"][0];
    assert_eq!(velocity["sprint_id"], json!(sprint_one_id));
    assert_eq!(velocity["committed"]["issues"], 2);
    assert_eq!(velocity["completed"]["issues"], 1);
    let by_status = &reports["distribution"]["by_status"];
    assert_eq!(by_status[0]["status_id"], json!(todo));
    assert_eq!(by_status[0]["issues"], 2);
    assert_eq!(by_status[1]["issues"], 1);
    assert_eq!(by_status[2]["issues"], 1);

    let reported = errors.text();
    assert!(
        reported.is_empty(),
        "event delivery reported errors: {reported}"
    );
    close_app(storage, delivery).await;
}
