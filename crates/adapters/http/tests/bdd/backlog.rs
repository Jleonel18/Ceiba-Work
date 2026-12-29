//! Step definitions of ordering the backlog (E6-4, D57).

use axum::http::Method;
use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::domain::IssueId;
use ceiba_kernel::{Clock, Id};
use cucumber::{then, when};
use serde_json::Value;

use crate::HttpWorld;
use crate::steps::{issue_id_of, issues_path, last_json, send_json};

/// The body of an order, with the identifiers the scenario knows put in
/// place of `<APP-1>` and `<otro uuid>`.
fn rank_body(world: &HttpWorld, body: &str) -> Value {
    let mut body = body.to_owned();
    for (key, id) in &world.issue_ids {
        body = body.replace(&format!("<{key}>"), id);
    }
    for (name, id) in &world.sprint_ids {
        body = body.replace(&format!("<sprint {name}>"), id);
    }
    let other = Id::new_v7(world.ports.clock.now()).to_string();
    serde_json::from_str(&body.replace("<otro uuid>", &other)).unwrap()
}

async fn send_rank(world: &mut HttpWorld, username: &str, key: &str, issue: &str, body: &str) {
    let body = rank_body(world, body);
    let path = format!("{}/{issue}/rank", issues_path(world, key));
    let answer = send_json(world, username, Method::PUT, path, body).await;
    world.last = Some(answer);
}

#[when(
    regex = r#"^"([^"]+)" ordena en el proyecto "([^"]+)" la tarea "([^"]+)" con el cuerpo (.+)$"#
)]
async fn ranks_issue(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_key: String,
    body: String,
) {
    let issue = issue_id_of(world, &issue_key);
    send_rank(world, &username, &key, &issue, &body).await;
}

#[when(
    regex = r#"^"([^"]+)" ordena en el proyecto "([^"]+)" la tarea con el identificador "([^"]+)" con el cuerpo (.+)$"#
)]
async fn ranks_issue_with_id(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue: String,
    body: String,
) {
    let issue = issue.replace(
        "<otro uuid>",
        &Id::new_v7(world.ports.clock.now()).to_string(),
    );
    send_rank(world, &username, &key, &issue, &body).await;
}

/// The rank the neighbour has stored now.
async fn stored_rank(world: &HttpWorld, key: &str) -> String {
    let id = IssueId::new(issue_id_of(world, key).parse().unwrap());
    let issue = world.ports.issues.find(id).await.unwrap().unwrap();
    issue.rank().as_str().to_owned()
}

fn answer_rank(world: &HttpWorld) -> String {
    last_json(world)["rank"]
        .as_str()
        .expect("a rank string")
        .to_owned()
}

#[then(expr = "la tarea de la respuesta queda después de {string}")]
async fn answer_after(world: &mut HttpWorld, key: String) {
    let neighbour = stored_rank(world, &key).await;
    let rank = answer_rank(world);
    // Ranks compare byte by byte (D54).
    assert!(
        rank.as_bytes() > neighbour.as_bytes(),
        "{rank:?} is not after {neighbour:?}"
    );
}

#[then(expr = "la tarea de la respuesta queda antes de {string}")]
async fn answer_before(world: &mut HttpWorld, key: String) {
    let neighbour = stored_rank(world, &key).await;
    let rank = answer_rank(world);
    assert!(
        rank.as_bytes() < neighbour.as_bytes(),
        "{rank:?} is not before {neighbour:?}"
    );
}
