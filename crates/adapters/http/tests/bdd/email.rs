//! Steps of what a person gets by email (E15-3).

use std::sync::atomic::Ordering;

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{last_json, send_json, send_without_body};

fn path(world: &HttpWorld) -> String {
    let organization = world.organization.as_ref().expect("an organization");
    format!("/organizations/{organization}/email")
}

#[given("que el servidor tiene un servidor de correo")]
async fn has_mail_server(world: &mut HttpWorld) {
    world.ports.can_send_email.store(true, Ordering::SeqCst);
}

#[when(expr = "{string} pide qué recibe por correo")]
async fn asks(world: &mut HttpWorld, browser: String) {
    let path = path(world);
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} elige recibir correos: {string} en {string}")]
async fn chooses(world: &mut HttpWorld, browser: String, wanted: String, language: String) {
    let path = path(world);
    let body = json!({ "wanted": wanted == "sí", "language": language });
    world.last = Some(send_json(world, &browser, Method::PUT, path, body).await);
}

#[then(expr = "recibe correos: {string} en {string}, y el servidor {string} puede enviarlos")]
async fn gets(world: &mut HttpWorld, wanted: String, language: String, can_send: String) {
    let answer = last_json(world);
    assert_eq!(answer["on"], json!(true));
    assert_eq!(answer["wanted"], json!(wanted == "sí"));
    assert_eq!(answer["language"], json!(language));
    assert_eq!(answer["can_send"], json!(can_send == "sí"));
    assert!(answer["address"].as_str().unwrap().contains('@'));
}

#[then("la respuesta dice que no hay correos que elegir")]
async fn off(world: &mut HttpWorld) {
    let answer = last_json(world);
    assert_eq!(answer["on"], json!(false));
    assert_eq!(answer["address"], Value::Null);
}
