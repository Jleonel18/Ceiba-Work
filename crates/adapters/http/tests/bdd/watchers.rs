//! Step definitions of the watcher and history routes (E4-7, D50).

use axum::http::Method;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{account_id_text, issue_id_of, issues_path, last_json, send_without_body};

fn watchers_path(world: &HttpWorld, project: &str, issue: &str) -> String {
    format!("{}/{issue}/watchers", issues_path(world, project))
}

pub(crate) fn history_path(world: &HttpWorld, project: &str, issue: &str) -> String {
    format!("{}/{issue}/history", issues_path(world, project))
}

async fn request_watch(world: &mut HttpWorld, username: &str, project: &str, issue: &str) {
    let issue = issue_id_of(world, issue);
    let path = format!("{}/me", watchers_path(world, project, &issue));
    world.last = Some(send_without_body(world, username, Method::PUT, path).await);
}

#[given(expr = "que {string} observa en el proyecto {string} la tarea {string}")]
async fn watcher_already_watches(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
) {
    request_watch(world, &username, &project, &issue).await;
    assert_eq!(world.last.as_ref().unwrap().status, 204);
}

#[when(expr = "{string} observa en el proyecto {string} la tarea {string}")]
async fn watches(world: &mut HttpWorld, username: String, project: String, issue: String) {
    request_watch(world, &username, &project, &issue).await;
}

#[when(expr = "{string} deja de observar en el proyecto {string} la tarea {string}")]
async fn unwatches(world: &mut HttpWorld, username: String, project: String, issue: String) {
    let issue = issue_id_of(world, &issue);
    let path = format!("{}/me", watchers_path(world, &project, &issue));
    world.last = Some(send_without_body(world, &username, Method::DELETE, path).await);
}

#[when(expr = "{string} consulta los observadores del proyecto {string} de la tarea {string}")]
async fn lists_watchers(world: &mut HttpWorld, username: String, project: String, issue: String) {
    let issue = issue_id_of(world, &issue);
    let path = watchers_path(world, &project, &issue);
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
}

#[when(expr = "{string} consulta el historial del proyecto {string} de la tarea {string}")]
async fn lists_history(world: &mut HttpWorld, username: String, project: String, issue: String) {
    let issue = issue_id_of(world, &issue);
    let path = history_path(world, &project, &issue);
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
}

#[when(
    expr = "{string} consulta el historial del proyecto {string} de la tarea {string} de {int} en {int}"
)]
async fn lists_history_page(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
    size: usize,
    _same: usize,
) {
    let issue = issue_id_of(world, &issue);
    let path = format!("{}?limit={size}", history_path(world, &project, &issue));
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
    remember_history_page(world);
}

#[when(
    expr = "{string} pide la siguiente página del historial del proyecto {string} de la tarea {string} de {int} en {int}"
)]
async fn next_history_page(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
    size: usize,
    _same: usize,
) {
    let next = last_json(world)["next"]
        .as_str()
        .expect("a cursor for the next page")
        .to_owned();
    let issue = issue_id_of(world, &issue);
    let path = format!(
        "{}?after={next}&limit={size}",
        history_path(world, &project, &issue)
    );
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
    remember_history_page(world);
}

/// Keeps the identifiers of the entries of a page that was answered.
fn remember_history_page(world: &mut HttpWorld) {
    if world
        .last
        .as_ref()
        .is_some_and(|answer| answer.status == 200)
    {
        let ids: Vec<String> = last_json(world)["entries"]
            .as_array()
            .expect("a list of history entries")
            .iter()
            .map(|entry| entry["event_id"].as_str().unwrap_or_default().to_owned())
            .collect();
        world.history_seen.extend(ids);
    }
}

#[when(
    expr = "{string} consulta el historial del proyecto {string} de la tarea {string} con la consulta {string}"
)]
async fn lists_history_with_query(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
    query: String,
) {
    let issue = issue_id_of(world, &issue);
    let path = format!("{}?{query}", history_path(world, &project, &issue));
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
}

#[then(expr = "la respuesta trae {int} entradas del historial y una página más")]
async fn page_with_more(world: &mut HttpWorld, count: usize) {
    let body = last_json(world);
    assert_eq!(body["entries"].as_array().map(Vec::len), Some(count));
    assert!(body["next"].is_string(), "no cursor in {body}");
}

#[then(expr = "la respuesta trae {int} entradas del historial y ninguna página más")]
async fn last_page(world: &mut HttpWorld, count: usize) {
    let body = last_json(world);
    assert_eq!(body["entries"].as_array().map(Vec::len), Some(count));
    assert_eq!(body["next"], Value::Null);
}

#[then(expr = "las páginas leídas traen {int} entradas distintas")]
async fn pages_are_disjoint(world: &mut HttpWorld, count: usize) {
    let mut seen = world.history_seen.clone();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), count);
    assert_eq!(world.history_seen.len(), count);
}

#[given(expr = "que el servidor permite {int} escrituras por minuto por cuenta")]
async fn server_allows_writes(world: &mut HttpWorld, writes: u32) {
    let config = ceiba_http::HttpConfig {
        writes_per_minute_per_account: writes,
        ..world.config.clone()
    };
    world.reconfigure(config);
}

#[given("que otra instancia del servidor atiende las siguientes peticiones")]
async fn another_instance(world: &mut HttpWorld) {
    // A new router over the same storage: nothing kept in memory survives.
    let config = world.config.clone();
    world.reconfigure(config);
}

#[then("el servidor responde 204 sin cuerpo")]
async fn answers_no_content(world: &mut HttpWorld) {
    let answer = world.last.as_ref().expect("an answer");
    assert_eq!(answer.status, 204, "{}", answer.text);
    assert!(answer.text.is_empty(), "{}", answer.text);
}

#[then("la respuesta trae estos observadores:")]
async fn answer_has_watchers(world: &mut HttpWorld, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let watchers = last_json(world)["watchers"]
        .as_array()
        .expect("a list of watchers");
    let mut actual = Vec::new();
    for watcher in watchers {
        let account_id = watcher["account_id"].as_str().expect("an account id");
        let mut name = None;
        for candidate in ["ana", "luis", "sara"] {
            if account_id == account_id_text(world, candidate).await {
                name = Some(candidate);
                break;
            }
        }
        actual.push(vec![
            name.unwrap_or_else(|| panic!("unknown watcher account id {account_id:?}"))
                .to_owned(),
            watcher["since"]
                .as_str()
                .expect("a start instant")
                .to_owned(),
        ]);
    }
    assert_eq!(actual, rows[1..].to_vec());
}

#[then(expr = "la respuesta trae un solo observador {string}")]
async fn answer_has_one_watcher(world: &mut HttpWorld, username: String) {
    let watchers = last_json(world)["watchers"]
        .as_array()
        .expect("a list of watchers");
    assert_eq!(watchers.len(), 1);
    assert_eq!(
        watchers[0]["account_id"],
        json!(account_id_text(world, &username).await)
    );
}

#[then(expr = "cada observador tiene los campos {string} y {string}")]
async fn each_watcher_has_fields(world: &mut HttpWorld, first: String, second: String) {
    let watchers = last_json(world)["watchers"]
        .as_array()
        .expect("a list of watchers");
    for watcher in watchers {
        assert!(watcher.get(&first).is_some(), "{watcher}");
        assert!(watcher.get(&second).is_some(), "{watcher}");
    }
}

#[then("la respuesta trae estas entradas del historial:")]
async fn answer_has_history(world: &mut HttpWorld, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let entries = last_json(world)["entries"]
        .as_array()
        .expect("a list of history entries");
    assert_eq!(entries.len(), rows.len() - 1);
    for (entry, expected) in entries.iter().zip(&rows[1..]) {
        assert_eq!(entry["kind"], Value::String(expected[0].clone()));
        for field in expected[1].split(", ") {
            assert!(entry.get(field).is_some(), "missing {field:?} from {entry}");
        }
    }
}

#[then("el cuerpo de la respuesta contiene la propiedad \"entries\"")]
async fn history_response_has_entries(world: &mut HttpWorld) {
    assert!(last_json(world)["entries"].is_array());
}

#[then("cada entrada lleva event_id, actor_id y occurred_at en RFC 3339 y UTC")]
async fn each_history_entry_has_metadata(world: &mut HttpWorld) {
    let entries = last_json(world)["entries"]
        .as_array()
        .expect("a list of history entries");
    for entry in entries {
        let event_id = entry["event_id"].as_str().expect("an event id");
        let actor_id = entry["actor_id"].as_str().expect("an actor id");
        let occurred_at = entry["occurred_at"].as_str().expect("an instant");
        assert!(event_id.parse::<ceiba_kernel::Id>().is_ok(), "{event_id}");
        assert!(actor_id.parse::<ceiba_kernel::Id>().is_ok(), "{actor_id}");
        assert!(
            ceiba_kernel::Timestamp::parse_rfc3339(occurred_at).is_ok()
                && occurred_at.ends_with('Z'),
            "{occurred_at}"
        );
    }
}

#[then("los valores anterior y nuevo del cambio de descripción son nulos")]
async fn description_values_are_private(world: &mut HttpWorld) {
    let entries = last_json(world)["entries"]
        .as_array()
        .expect("a list of history entries");
    let description = entries
        .iter()
        .find(|entry| entry["kind"] == "field_changed" && entry["field"] == "description")
        .expect("a description change");
    assert!(description["old_value"].is_null());
    assert!(description["new_value"].is_null());
}

#[when(
    regex = r#"^"([^"]+)" envía "([^"]+)" a "([^"]+)" para la tarea "([^"]+)" del proyecto "([^"]+)"$"#
)]
async fn sends_to_issue_resource(
    world: &mut HttpWorld,
    username: String,
    method: String,
    resource: String,
    issue: String,
    project: String,
) {
    let issue = issue_id_of(world, &issue);
    let path = format!("{}/{issue}{resource}", issues_path(world, &project));
    let method = method.parse::<Method>().expect("a valid HTTP method");
    world.last = Some(send_without_body(world, &username, method, path).await);
}

#[when(
    regex = r#"^"([^"]+)" envía "([^"]+)" a "([^"]+)" con el identificador "([^"]+)" en el proyecto "([^"]+)"$"#
)]
async fn sends_to_issue_resource_with_id(
    world: &mut HttpWorld,
    username: String,
    method: String,
    resource: String,
    issue: String,
    project: String,
) {
    let path = format!("{}/{issue}{resource}", issues_path(world, &project));
    let method = method.parse::<Method>().expect("a valid HTTP method");
    world.last = Some(send_without_body(world, &username, method, path).await);
}
