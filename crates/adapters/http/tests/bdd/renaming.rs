//! Step definitions of changing the name of the organization (E18-8, D108).

use axum::http::Method;
use cucumber::when;
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{Call, organization, send, send_from};

fn rename(world: &HttpWorld, body: Value) -> Call<'static> {
    let path = format!("/organizations/{}/name", organization(world));
    Call::new(Method::PUT, path).with_body(body)
}

#[when(expr = "el navegador {string} cambia el nombre {string} por {string}")]
async fn renames(world: &mut HttpWorld, username: String, seen: String, name: String) {
    let call = rename(world, json!({ "name": name, "current_name": seen }));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "un navegador sin sesión cambia el nombre {string} por {string}")]
async fn renames_without_session(world: &mut HttpWorld, seen: String, name: String) {
    let call = rename(world, json!({ "name": name, "current_name": seen }));
    world.last = Some(send(&world.app, call).await);
}

#[when(expr = "el navegador {string} cambia el nombre sin decir cuál veía")]
async fn renames_unseen(world: &mut HttpWorld, username: String) {
    let call = rename(world, json!({ "name": "Taller Norte" }));
    world.last = Some(send_from(world, &username, call).await);
}
