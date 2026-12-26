//! Steps of changing and deleting many issues at once (E8-4).

use axum::http::Method;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::steps::{
    Call, issue_id_of, last_json, project_path, send, send_body, send_from, status_id_of,
};
use crate::{Answer, HttpWorld};

/// The route of the two operations, by the verb of the scenario.
fn path(world: &HttpWorld, key: &str, verb: &str) -> String {
    let route = match verb {
        "cambia" => "changes",
        "elimina" => "deletions",
        other => panic!("unknown operation {other:?}"),
    };
    format!("{}/issues/{route}", project_path(world, key))
}

/// The statuses of the project, named `<estado En curso>`.
async fn with_statuses(world: &HttpWorld, key: &str, body: &str) -> String {
    let mut body = body.to_owned();
    for name in ["Por hacer", "En curso", "Hecho"] {
        let placeholder = format!("<estado {name}>");
        if body.contains(&placeholder) {
            let id = status_id_of(world, key, name).await;
            body = body.replace(&placeholder, &id);
        }
    }
    body
}

async fn ask(world: &mut HttpWorld, username: &str, verb: &str, key: &str, body: &str) -> Answer {
    let path = path(world, key, verb);
    let body = with_statuses(world, key, body).await;
    send_body(world, username, Method::POST, path, &body).await
}

#[when(
    regex = r#"^"([^"]+)" (cambia|elimina) en bloque en el proyecto "([^"]+)" con el cuerpo (.+)$"#
)]
async fn asks(world: &mut HttpWorld, username: String, verb: String, key: String, body: String) {
    world.last = Some(ask(world, &username, &verb, &key, &body).await);
}

#[given(
    regex = r#"^que "([^"]+)" ya cambió en bloque en el proyecto "([^"]+)" con el cuerpo (.+)$"#
)]
async fn changed_before(world: &mut HttpWorld, username: String, key: String, body: String) {
    let answer = ask(world, &username, "cambia", &key, &body).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    assert_eq!(answer.json.unwrap()["failed"], json!([]));
}

#[when(
    regex = r#"^un navegador sin sesión (cambia|elimina) en bloque en el proyecto "([^"]+)" con el cuerpo (.+)$"#
)]
async fn asks_without_session(world: &mut HttpWorld, verb: String, key: String, body: String) {
    let body = body.replace("<APP-2>", &issue_id_of(world, "APP-2"));
    let call = Call::new(Method::POST, path(world, &key, &verb))
        .with_body(serde_json::from_str(&body).unwrap());
    world.last = Some(send(&world.app, call).await);
}

#[when(
    regex = r#"^"([^"]+)" (cambia|elimina) en bloque (\d+) tareas que no existen del proyecto "([^"]+)"$"#
)]
async fn asks_for_many(
    world: &mut HttpWorld,
    username: String,
    verb: String,
    count: usize,
    key: String,
) {
    let ids: Vec<String> = (0..count)
        .map(|index| format!("0196f9a2-7c1e-7d3a-9b2f-{index:012x}"))
        .collect();
    let mut body = json!({ "issue_ids": ids });
    if verb == "cambia" {
        body["change"] = json!({ "priority": "low" });
    }
    let call = Call::new(Method::POST, path(world, &key, &verb)).with_body(body);
    world.last = Some(send_from(world, &username, call).await);
}

fn list<'a>(world: &'a HttpWorld, field: &str) -> &'a Vec<Value> {
    last_json(world)[field]
        .as_array()
        .unwrap_or_else(|| panic!("no list {field:?}: {}", last_json(world)))
}

/// The keys quoted in a list such as `"A", "B" y "C"`.
fn keys(list: &str) -> Vec<&str> {
    list.split('"').skip(1).step_by(2).collect()
}

#[then(regex = r#"^la respuesta trae cambiadas las tareas (.+)$"#)]
async fn changed_issues(world: &mut HttpWorld, expected: String) {
    let changed: Vec<&str> = list(world, "issues")
        .iter()
        .map(|issue| issue["key"].as_str().unwrap())
        .collect();
    assert_eq!(changed, keys(&expected));
}

#[then(regex = r#"^la respuesta trae eliminadas las tareas (.+)$"#)]
async fn deleted_issues(world: &mut HttpWorld, expected: String) {
    let expected: Vec<String> = keys(&expected)
        .iter()
        .map(|key| issue_id_of(world, key))
        .collect();
    assert_eq!(last_json(world)["deleted"], json!(expected));
}

#[then(expr = "la respuesta no rechaza ninguna tarea")]
async fn nothing_failed(world: &mut HttpWorld) {
    assert_eq!(last_json(world)["failed"], json!([]));
}

#[then(expr = "la respuesta rechaza {int} tareas")]
async fn failed_count(world: &mut HttpWorld, count: usize) {
    assert_eq!(list(world, "failed").len(), count);
}

/// Each row: the key of an issue, `otro uuid` for one the scenario made up,
/// or the text that was sent.
#[then(expr = "la respuesta rechaza en orden:")]
async fn failed_in_order(world: &mut HttpWorld, step: &Step) {
    let rows = &step.table.as_ref().expect("a table").rows;
    let failed = list(world, "failed");
    assert_eq!(failed.len(), rows.len() - 1, "{failed:?}");
    for (row, entry) in rows.iter().skip(1).zip(failed) {
        let (issue, code) = (row[0].as_str(), row[1].as_str());
        let id = entry["issue_id"].as_str().unwrap();
        match issue {
            "otro uuid" => assert!(!world.issue_ids.values().any(|known| known == id)),
            key if world.issue_ids.contains_key(key) => {
                assert_eq!(id, issue_id_of(world, key));
            }
            sent => assert_eq!(id, sent),
        }
        assert_eq!(entry, &json!({ "issue_id": id, "code": code }));
    }
}

#[then(expr = "cada tarea cambiada es como en la lista del proyecto {string}")]
async fn as_in_the_list(world: &mut HttpWorld, key: String) {
    let changed = list(world, "issues").clone();
    let call = Call::new(Method::GET, format!("{}/issues", project_path(world, &key)));
    let listed = send_from(world, "luis", call).await.json.unwrap();
    for issue in changed {
        assert!(
            listed["issues"].as_array().unwrap().contains(&issue),
            "{issue} is not in {listed}"
        );
    }
}

#[then(regex = r#"^la tarea "([^"]+)" de la respuesta tiene (\{.+\})$"#)]
async fn issue_has(world: &mut HttpWorld, key: String, fields: String) {
    let mut fields = fields.replace(
        "<luis>",
        &crate::steps::account_id_text(world, "luis").await,
    );
    for (name, id) in &world.sprint_ids {
        fields = fields.replace(&format!("<sprint {name}>"), id);
    }
    for (name, id) in &world.version_ids {
        fields = fields.replace(&format!("<versión {name}>"), id);
    }
    let fields: Value = serde_json::from_str(&fields).unwrap();
    let id = issue_id_of(world, &key);
    let issue = list(world, "issues")
        .iter()
        .find(|issue| issue["issue_id"] == json!(id))
        .unwrap_or_else(|| panic!("{key} is not in the answer"));
    for (field, value) in fields.as_object().unwrap() {
        assert_eq!(&issue[field], value, "{field} of {issue}");
    }
}

#[then(regex = r#"^la lista del proyecto "([^"]+)" trae solo las tareas (.+)$"#)]
async fn only_these_remain(world: &mut HttpWorld, key: String, expected: String) {
    let call = Call::new(Method::GET, format!("{}/issues", project_path(world, &key)));
    let listed = send_from(world, "luis", call).await.json.unwrap();
    let listed: Vec<&str> = listed["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .map(|issue| issue["key"].as_str().unwrap())
        .collect();
    assert_eq!(listed, keys(&expected));
}
