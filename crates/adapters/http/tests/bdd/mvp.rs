//! Steps of the walk of the whole MVP through the API (E13-3, D58). The
//! rest of the walk uses the steps of each story.

use cucumber::{then, when};
use serde_json::Value;

use crate::HttpWorld;
use crate::steps::{list_issues, plan_issue, status_id_of};

/// The keys between quotes of a list such as `"APP-1", "APP-2" y "APP-3"`.
fn keys(list: &str) -> Vec<String> {
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The keys of `issues`, in the order of the project (D54): by rank, then
/// by number.
fn in_order(mut issues: Vec<Value>) -> Vec<String> {
    issues.sort_by(|a, b| {
        a["rank"]
            .as_str()
            .cmp(&b["rank"].as_str())
            .then(a["number"].as_u64().cmp(&b["number"].as_u64()))
    });
    issues
        .iter()
        .map(|issue| issue["key"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[when(expr = "{string} planifica la tarea {string} del proyecto {string} en el sprint {string}")]
async fn plans_issue(
    world: &mut HttpWorld,
    username: String,
    issue_key: String,
    key: String,
    sprint: String,
) {
    plan_issue(world, &username, &issue_key, &key, &sprint).await;
}

/// Every issue of the project in a status, as `username` reads it, in the
/// order the columns of the board use (D54). The board may leave some out
/// (the active sprint, D55; a closed sprint, D58): this is the order, not
/// what a column shows.
#[then(
    regex = r#"^"([^"]+)" lee en el proyecto "([^"]+)" que las tareas del estado "([^"]+)" son (.+), por rango y después por número$"#
)]
async fn status_in_order(
    world: &mut HttpWorld,
    username: String,
    key: String,
    status: String,
    list: String,
) {
    let status = status_id_of(world, &key, &status).await;
    let issues = list_issues(world, &username, &key)
        .await
        .into_iter()
        .filter(|issue| issue["status_id"] == Value::String(status.clone()))
        .collect();
    assert_eq!(in_order(issues), keys(&list));
}

/// The rows of the section «Backlog» of the backlog view (D57), as
/// `username` reads them: the stories, tasks and bugs without a sprint, by
/// rank and then by number.
#[then(
    regex = r#"^"([^"]+)" lee en el proyecto "([^"]+)" que el backlog tiene (.+), por rango y después por número$"#
)]
async fn backlog_in_order(world: &mut HttpWorld, username: String, key: String, list: String) {
    let issues = list_issues(world, &username, &key)
        .await
        .into_iter()
        .filter(|issue| issue["sprint_id"].is_null())
        .filter(|issue| matches!(issue["type"].as_str(), Some("story" | "task" | "bug")))
        .collect();
    assert_eq!(in_order(issues), keys(&list));
}
