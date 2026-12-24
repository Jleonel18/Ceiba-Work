//! Steps of the versions of a project (E7-1, D84).

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::steps::{Call, issue_id_of, issues_path, last_json, project_path, send_body, send_from};
use crate::{Answer, HttpWorld};

fn versions_path(world: &HttpWorld, key: &str) -> String {
    format!("{}/versions", project_path(world, key))
}

fn version_id(world: &HttpWorld, name: &str) -> String {
    world
        .version_ids
        .get(name)
        .unwrap_or_else(|| panic!("no version {name:?} was created"))
        .clone()
}

#[when(regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" una versión con el cuerpo (.+)$"#)]
async fn creates(world: &mut HttpWorld, username: String, key: String, body: String) {
    let path = versions_path(world, &key);
    world.last = Some(send_body(world, &username, Method::POST, path, &body).await);
}

#[given(expr = "que {string} creó en el proyecto {string} la versión {string}")]
async fn created(world: &mut HttpWorld, username: String, key: String, name: String) {
    let path = versions_path(world, &key);
    let body = json!({ "name": name }).to_string();
    let answer = send_body(world, &username, Method::POST, path, &body).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
    let id = answer.json.unwrap()["version_id"]
        .as_str()
        .unwrap()
        .to_owned();
    world.version_ids.insert(name, id);
}

#[when(expr = "{string} lista las versiones del proyecto {string}")]
async fn lists(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::GET, versions_path(world, &key));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(
    regex = r#"^"([^"]+)" edita en el proyecto "([^"]+)" la versión "([^"]+)" con el cuerpo (.+)$"#
)]
async fn edits(world: &mut HttpWorld, username: String, key: String, name: String, body: String) {
    let path = format!(
        "{}/{}",
        versions_path(world, &key),
        version_id(world, &name)
    );
    world.last = Some(send_body(world, &username, Method::PUT, path, &body).await);
}

#[when(
    regex = r#"^"([^"]+)" edita en el proyecto "([^"]+)" la versión con identificador "([^"]+)" con el cuerpo (.+)$"#
)]
async fn edits_with_id(
    world: &mut HttpWorld,
    username: String,
    key: String,
    id: String,
    body: String,
) {
    let path = format!("{}/{id}", versions_path(world, &key));
    world.last = Some(send_body(world, &username, Method::PUT, path, &body).await);
}

async fn release(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    name: &str,
    body: &str,
) -> Answer {
    let path = format!(
        "{}/{}/release",
        versions_path(world, key),
        version_id(world, name)
    );
    send_body(world, username, Method::POST, path, body).await
}

#[when(
    regex = r#"^"([^"]+)" publica en el proyecto "([^"]+)" la versión "([^"]+)" con el cuerpo (.+)$"#
)]
async fn releases(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    body: String,
) {
    world.last = Some(release(world, &username, &key, &name, &body).await);
}

#[given(expr = "que {string} publicó en el proyecto {string} la versión {string}")]
async fn released(world: &mut HttpWorld, username: String, key: String, name: String) {
    let answer = release(world, &username, &key, &name, r#"{"revision":1}"#).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
}

#[given(expr = "que {string} puso la tarea {string} del proyecto {string} en la versión {string}")]
async fn put(world: &mut HttpWorld, username: String, issue: String, key: String, name: String) {
    let path = format!(
        "{}/{}",
        issues_path(world, &key),
        issue_id_of(world, &issue)
    );
    let body = json!({
        "revision": 1,
        "title": "Publicar la aplicación",
        "version_id": version_id(world, &name),
    })
    .to_string();
    let answer = send_body(world, &username, Method::PUT, path, &body).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
}

#[then(regex = r"^la versión de la respuesta tiene (\{.+\})$")]
async fn has(world: &mut HttpWorld, expected: String) {
    let expected: Value = serde_json::from_str(&expected).unwrap();
    let version = last_json(world);
    for (field, value) in expected.as_object().unwrap() {
        assert_eq!(&version[field], value, "{field} of {version}");
    }
    for field in ["version_id", "created_at", "updated_at"] {
        assert!(version[field].is_string(), "{field} of {version}");
    }
}

#[then(expr = "la lista trae las versiones {string} y {string}")]
async fn list_has(world: &mut HttpWorld, first: String, second: String) {
    let mut names: Vec<&str> = last_json(world)["versions"]
        .as_array()
        .expect("a list of versions")
        .iter()
        .map(|version| version["name"].as_str().unwrap())
        .collect();
    // Created at the same instant of a stopped clock: their order is that of
    // `planning`, which its own scenarios check.
    names.sort_unstable();
    assert_eq!(names, [first, second]);
}

#[then(expr = "la tarea de la respuesta está en la versión {string}")]
async fn issue_in(world: &mut HttpWorld, name: String) {
    let expected = version_id(world, &name);
    assert_eq!(last_json(world)["version_id"], json!(expected));
}

#[then("la tarea de la respuesta no tiene versión")]
async fn issue_in_none(world: &mut HttpWorld) {
    assert_eq!(last_json(world).get("version_id"), Some(&Value::Null));
}

#[then(expr = "la tarea {string} de la lista está en la versión {string}")]
async fn listed_issue_in(world: &mut HttpWorld, issue: String, name: String) {
    let expected = version_id(world, &name);
    let listed = last_json(world)["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .find(|candidate| candidate["key"] == json!(issue))
        .expect("the issue is listed");
    assert_eq!(listed["version_id"], json!(expected));
}
