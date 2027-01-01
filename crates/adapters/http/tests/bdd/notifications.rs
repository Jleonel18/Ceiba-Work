//! Steps of the notifications of a person (E9-1, E9-2).

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::plugins::choose;
use crate::steps::{issue_id_of, last, last_json, send_json, send_without_body};

fn path(world: &HttpWorld) -> String {
    let organization = world.organization.as_ref().expect("an organization");
    format!("/organizations/{organization}/notifications")
}

fn notifications(world: &HttpWorld) -> &Vec<Value> {
    last_json(world)["notifications"].as_array().unwrap()
}

async fn mark(world: &mut HttpWorld, browser: &str, ids: Vec<Value>) {
    let path = format!("{}/read", path(world));
    let body = json!({ "ids": ids });
    world.last = Some(send_json(world, browser, Method::POST, path, body).await);
}

#[given(expr = "que {string} eligió los plugins {string}")]
async fn chose(world: &mut HttpWorld, browser: String, plugins: String) {
    choose(world, &browser, "team", &plugins, 0).await;
    assert_eq!(last(world).status, 200);
}

#[when(expr = "{string} pide sus avisos")]
async fn asks(world: &mut HttpWorld, browser: String) {
    let path = path(world);
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} marca como leídos los avisos de la respuesta")]
async fn marks_shown(world: &mut HttpWorld, browser: String) {
    let shown = notifications(world).iter();
    let ids = shown.map(|shown| shown["id"].clone()).collect();
    mark(world, &browser, ids).await;
}

#[when(expr = "{string} marca como leídos {int} avisos")]
async fn marks_many(world: &mut HttpWorld, browser: String, count: usize) {
    mark(world, &browser, vec![json!("x"); count]).await;
}

#[then(expr = "la respuesta trae {int} avisos y {int} sin leer")]
async fn answers(world: &mut HttpWorld, count: usize, unread: usize) {
    assert_eq!(last_json(world)["on"], json!(true));
    assert_eq!(notifications(world).len(), count);
    assert_eq!(last_json(world)["unread"], json!(unread));
}

#[then("la respuesta dice que no hay campana")]
async fn no_bell(world: &mut HttpWorld) {
    let expected = json!({ "on": false, "unread": 0, "notifications": [] });
    assert_eq!(*last_json(world), expected);
}

#[then(expr = "el primer aviso es {string} del {string}")]
async fn first_is(world: &mut HttpWorld, expected: String, occurred_at: String) {
    let first = &notifications(world)[0];
    let text = |field: &str| first[field].as_str().unwrap();
    let told = format!(
        "{} {} {} {}",
        text("actor"),
        text("reason"),
        text("issue_key"),
        text("issue_title")
    );
    assert_eq!(told, expected);
    assert_eq!(text("occurred_at"), occurred_at);
    assert_eq!(first["status"], Value::Null);
}

#[then(expr = "el primer aviso lleva a esa tarea del proyecto {string}")]
async fn first_leads(world: &mut HttpWorld, project: String) {
    let first = &notifications(world)[0];
    let key = first["issue_key"].as_str().unwrap();
    assert_eq!(first["project_id"], json!(world.projects[&project]));
    assert_eq!(first["issue_id"], json!(issue_id_of(world, key)));
}

/// The name and the identifier of each organization of the person (E9-3).
async fn named(world: &mut HttpWorld, browser: &str) -> Vec<(String, String)> {
    let me = send_without_body(world, browser, Method::GET, "/me".to_owned()).await;
    let mine = me.json.unwrap()["organizations"].clone();
    let text = |one: &Value, field: &str| one[field].as_str().unwrap().to_owned();
    let mine = mine.as_array().unwrap().iter();
    mine.map(|one| (text(one, "name"), text(one, "id")))
        .collect()
}

#[when(expr = "{string} elige en {string} los plugins {string}")]
async fn chooses_in(world: &mut HttpWorld, browser: String, organization: String, plugins: String) {
    let mut mine = named(world, &browser).await.into_iter();
    let (_, id) = mine.find(|(name, _)| *name == organization).unwrap();
    let before = world.organization.replace(id);
    choose(world, &browser, "team", &plugins, 0).await;
    world.organization = before;
    assert_eq!(last(world).status, 200);
}

#[when(expr = "{string} pide sus avisos sin leer de cada organización")]
async fn asks_of_each(world: &mut HttpWorld, browser: String) {
    let path = "/account/notifications".to_owned();
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
    world.asked_by = Some(browser);
}

#[then(expr = "la respuesta trae los avisos sin leer {string}")]
async fn unread_of_each(world: &mut HttpWorld, expected: String) {
    let answer = last_json(world)["organizations"].clone();
    let browser = world.asked_by.clone().unwrap();
    let mine = named(world, &browser).await;
    let told: Vec<String> = answer
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            let (name, _) = mine.iter().find(|(_, id)| one["id"] == json!(id)).unwrap();
            format!("{name}: {}", one["unread"])
        })
        .collect();
    assert_eq!(told.join(", "), expected);
}
