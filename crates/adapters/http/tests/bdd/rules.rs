//! Steps of the rules of a project (E2-6, D86).

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::Value;

use crate::steps::{Call, issue_path, project_path, send_body, send_from};
use crate::{Answer, HttpWorld};

async fn change(world: &mut HttpWorld, username: &str, key: &str, body: &str) -> Answer {
    let path = format!("{}/rules", project_path(world, key));
    send_body(world, username, Method::PUT, path, body).await
}

#[when(regex = r#"^"([^"]+)" cambia las reglas del proyecto "([^"]+)" con el cuerpo (.+)$"#)]
async fn changes(world: &mut HttpWorld, username: String, key: String, body: String) {
    world.last = Some(change(world, &username, &key, &body).await);
}

#[given(
    regex = r#"^que "([^"]+)" ya cambió las reglas del proyecto "([^"]+)" con el cuerpo (.+)$"#
)]
async fn changed(world: &mut HttpWorld, username: String, key: String, body: String) {
    let answer = change(world, &username, &key, &body).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
}

#[then(regex = r"^la respuesta trae las reglas (.+)$")]
async fn answer_has_rules(world: &mut HttpWorld, rules: String) {
    let expected: Value = serde_json::from_str(&rules).unwrap();
    let answer = world.last.as_ref().expect("an answer");
    assert_eq!(answer.status, 200, "{}", answer.text);
    let project = answer.json.as_ref().expect("a JSON body");
    assert_eq!(project["rules"], expected);
}

#[when(
    expr = "{string} elimina en el proyecto {string} la tarea {string} con la consulta {string}"
)]
async fn deletes_with_query(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue: String,
    query: String,
) {
    let path = format!("{}{query}", issue_path(world, &key, &issue));
    world.last = Some(send_from(world, &username, Call::new(Method::DELETE, path)).await);
}
