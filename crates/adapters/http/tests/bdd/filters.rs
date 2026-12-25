//! Steps of the saved filters (E8-2).

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::local::APP;
use crate::steps::{Call, last_json, project_path, send, send_body, send_from};
use crate::{Answer, HttpWorld};

fn filters_path(world: &HttpWorld, key: &str) -> String {
    format!("{}/filters", project_path(world, key))
}

fn filter_path(world: &HttpWorld, key: &str, name: &str) -> String {
    let id = world
        .filter_ids
        .get(name)
        .unwrap_or_else(|| panic!("no filter {name:?} was saved"));
    format!("{}/{id}", filters_path(world, key))
}

async fn save(world: &mut HttpWorld, username: &str, key: &str, body: &str) -> Answer {
    let path = filters_path(world, key);
    send_body(world, username, Method::POST, path, body).await
}

async fn list(world: &mut HttpWorld, username: &str, key: &str, rest: &str) -> Answer {
    let path = format!("{}{rest}", filters_path(world, key));
    send_from(world, username, Call::new(Method::GET, path)).await
}

fn names(answer: &Answer) -> Vec<String> {
    answer.json.as_ref().unwrap()["filters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|filter| filter["name"].as_str().unwrap().to_owned())
        .collect()
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[when(regex = r#"^"([^"]+)" guarda en el proyecto "([^"]+)" un filtro con el cuerpo (.+)$"#)]
async fn saves(world: &mut HttpWorld, username: String, key: String, body: String) {
    world.last = Some(save(world, &username, &key, &body).await);
}

#[when(regex = r#"^la aplicación guarda en el proyecto "([^"]+)" un filtro con el cuerpo (.+)$"#)]
async fn app_saves(world: &mut HttpWorld, key: String, body: String) {
    world.last = Some(save(world, APP, &key, &body).await);
}

#[given(
    regex = r#"^que "([^"]+)" guardó en el proyecto "([^"]+)" el filtro "([^"]+)"( compartido)? con la consulta «(.*)»$"#
)]
async fn saved(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    shared: String,
    query: String,
) {
    let body = json!({ "name": name, "query": query, "shared": !shared.is_empty() }).to_string();
    let answer = save(world, &username, &key, &body).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
    let id = answer.json.unwrap()["filter_id"]
        .as_str()
        .unwrap()
        .to_owned();
    world.filter_ids.insert(name, id);
}

#[given(expr = "que {string} guardó {int} filtros en el proyecto {string}")]
async fn saved_many(world: &mut HttpWorld, username: String, count: usize, key: String) {
    for number in 0..count {
        let body = json!({ "name": format!("Filtro {number}"), "query": "" }).to_string();
        let answer = save(world, &username, &key, &body).await;
        assert_eq!(answer.status, 201, "{}", answer.text);
    }
}

#[when(expr = "{string} lista los filtros del proyecto {string}")]
async fn lists(world: &mut HttpWorld, username: String, key: String) {
    world.last = Some(list(world, &username, &key, "").await);
}

#[when(expr = "{string} lista los filtros del proyecto {string} en {string}")]
async fn lists_in(world: &mut HttpWorld, username: String, key: String, language: String) {
    let rest = format!("?language={language}");
    world.last = Some(list(world, &username, &key, &rest).await);
}

#[when(expr = "{string} pide en el proyecto {string} los filtros {string}")]
async fn asks_raw(world: &mut HttpWorld, username: String, key: String, rest: String) {
    world.last = Some(list(world, &username, &key, &rest).await);
}

#[when(expr = "alguien sin sesión lista los filtros del proyecto {string}")]
async fn anonymous_lists(world: &mut HttpWorld, key: String) {
    let call = Call::new(Method::GET, filters_path(world, &key));
    world.last = Some(send(&world.app, call).await);
}

#[when(
    regex = r#"^"([^"]+)" edita en el proyecto "([^"]+)" el filtro "([^"]+)" con el cuerpo (.+)$"#
)]
async fn edits(world: &mut HttpWorld, username: String, key: String, name: String, body: String) {
    let path = filter_path(world, &key, &name);
    world.last = Some(send_body(world, &username, Method::PUT, path, &body).await);
}

#[given(
    regex = r#"^que "([^"]+)" editó en el proyecto "([^"]+)" el filtro "([^"]+)" con el cuerpo (.+)$"#
)]
async fn edited(world: &mut HttpWorld, username: String, key: String, name: String, body: String) {
    let path = filter_path(world, &key, &name);
    let answer = send_body(world, &username, Method::PUT, path, &body).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
}

#[when(expr = "{string} borra en el proyecto {string} el filtro {string}")]
async fn deletes(world: &mut HttpWorld, username: String, key: String, name: String) {
    let call = Call::new(Method::DELETE, filter_path(world, &key, &name));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} borra en el proyecto {string} el filtro con identificador {string}")]
async fn deletes_by_id(world: &mut HttpWorld, username: String, key: String, id: String) {
    let call = Call::new(
        Method::DELETE,
        format!("{}/{id}", filters_path(world, &key)),
    );
    world.last = Some(send_from(world, &username, call).await);
}

#[then(regex = r"^el filtro de la respuesta tiene (\{.+\})$")]
async fn has(world: &mut HttpWorld, expected: String) {
    let mut expected: Value = serde_json::from_str(&expected).unwrap();
    if expected.get("owner_id") == Some(&json!("<luis>")) {
        expected["owner_id"] = json!(crate::steps::account_id_text(world, "luis").await);
    }
    let filter = last_json(world);
    for (field, value) in expected.as_object().unwrap() {
        assert_eq!(&filter[field], value, "{field} of {filter}");
    }
    assert!(filter["filter_id"].is_string(), "{filter}");
}

#[then(regex = r"^la lista trae los filtros (.+)$")]
async fn has_filters(world: &mut HttpWorld, expected: String) {
    let answer = crate::steps::last(world);
    assert_eq!(names(answer), quoted(&expected), "{}", answer.text);
}

#[then(regex = r"^los filtros de la lista tienen la consulta «(.*)»$")]
async fn filters_have_query(world: &mut HttpWorld, query: String) {
    for filter in last_json(world)["filters"].as_array().unwrap() {
        assert_eq!(filter["query"], json!(query), "{filter}");
    }
}

#[then(expr = "{string} no tiene filtros en el proyecto {string}")]
async fn has_none(world: &mut HttpWorld, username: String, key: String) {
    let answer = list(world, &username, &key, "").await;
    assert_eq!(names(&answer), Vec::<String>::new());
}

#[then(regex = r#"^la aplicación lista en el proyecto "([^"]+)" los filtros (.+)$"#)]
async fn app_lists(world: &mut HttpWorld, key: String, expected: String) {
    let answer = list(world, APP, &key, "").await;
    assert_eq!(names(&answer), quoted(&expected), "{}", answer.text);
}
