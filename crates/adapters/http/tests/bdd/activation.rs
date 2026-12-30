//! Step definitions of the routes that deactivate and reactivate an account
//! (E1-10, D103).

use axum::http::Method;
use cucumber::{given, when};
use serde_json::json;

use crate::steps::{Call, PASSWORD, send_from};
use crate::{Answer, HttpWorld};

async fn deactivate(world: &mut HttpWorld, name: &str, password: &str) -> Answer {
    let call =
        Call::new(Method::POST, "/account/deactivation").with_body(json!({ "password": password }));
    send_from(world, name, call).await
}

#[when(expr = "el navegador {string} desactiva la cuenta con la contraseña {string}")]
async fn deactivates(world: &mut HttpWorld, name: String, password: String) {
    world.last = Some(deactivate(world, &name, &password).await);
}

#[when(expr = "el navegador {string} desactiva la cuenta {int} veces con la contraseña {string}")]
async fn deactivates_many_times(
    world: &mut HttpWorld,
    name: String,
    times: usize,
    password: String,
) {
    for _ in 0..times {
        world.last = Some(deactivate(world, &name, &password).await);
    }
}

#[given(expr = "que el navegador {string} desactivó la cuenta")]
async fn has_deactivated(world: &mut HttpWorld, name: String) {
    let answer = deactivate(world, &name, PASSWORD).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

async fn enter(world: &mut HttpWorld, path: &'static str, who: &str, name: &str, password: &str) {
    let call = Call::new(Method::POST, path)
        .with_body(json!({ "username": who, "password": password, "device": name }));
    world.last = Some(send_from(world, name, call).await);
}

#[when(expr = "{string} inicia sesión en el navegador {string} con la contraseña {string}")]
async fn logs_in(world: &mut HttpWorld, username: String, name: String, password: String) {
    enter(world, "/sessions", &username, &name, &password).await;
}

#[when(expr = "{string} reactiva su cuenta desde el navegador {string} con la contraseña {string}")]
async fn reactivates(world: &mut HttpWorld, username: String, name: String, password: String) {
    enter(world, "/sessions/reactivation", &username, &name, &password).await;
}
