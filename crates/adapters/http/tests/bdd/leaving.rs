//! Step definitions of leaving an organization on one's own (E18-9, D109).

use axum::http::Method;
use cucumber::{then, when};
use serde_json::Value;

use crate::HttpWorld;
use crate::steps::{Call, organization, send, send_from};

fn departure(world: &HttpWorld) -> Call<'static> {
    let path = format!("/organizations/{}/departure", organization(world));
    Call::new(Method::POST, path)
}

#[when(expr = "el navegador {string} sale de la organización")]
async fn leaves(world: &mut HttpWorld, username: String) {
    let call = departure(world);
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "un navegador sin sesión pide salir de la organización")]
async fn leaves_without_session(world: &mut HttpWorld) {
    let call = departure(world);
    world.last = Some(send(&world.app, call).await);
}

/// What the browser of `viewer` sees of a member, if they see them.
async fn member_seen(world: &mut HttpWorld, viewer: &str, username: &str) -> Option<Value> {
    let path = format!("/organizations/{}/members", organization(world));
    let answer = send_from(world, viewer, Call::new(Method::GET, path)).await;
    assert_eq!(answer.status, 200);
    answer.json.unwrap()["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|member| member["username"] == username)
        .cloned()
}

#[then(expr = "el navegador {string} ve a {string} como quien salió, sin su correo")]
async fn sees_as_gone(world: &mut HttpWorld, viewer: String, username: String) {
    let gone = member_seen(world, &viewer, &username).await.unwrap();
    assert_eq!(gone["left"], true);
    assert_eq!(gone["expelled"], false);
    assert_eq!(gone["email"], Value::Null);
    let own = member_seen(world, &viewer, &viewer).await.unwrap();
    assert_eq!(own["left"], false);
}

#[then(expr = "el navegador {string} no ve a {string} entre los miembros")]
async fn does_not_see(world: &mut HttpWorld, viewer: String, username: String) {
    assert_eq!(member_seen(world, &viewer, &username).await, None);
}
