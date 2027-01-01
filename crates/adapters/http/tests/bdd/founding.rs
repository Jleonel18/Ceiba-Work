//! Step definitions of founding one more organization (E18-1, D107).

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::json;

use crate::HttpWorld;
use crate::steps::{Call, send, send_from};

fn found(name: &str) -> Call<'static> {
    Call::new(Method::POST, "/account/organizations".to_owned())
        .with_body(json!({ "organization_name": name }))
}

#[given(expr = "que el servidor permite {int} organización/organizaciones por persona")]
async fn server_allows(world: &mut HttpWorld, max_owned: u32) {
    let config = ceiba_http::HttpConfig {
        max_owned_organizations: max_owned,
        ..world.config.clone()
    };
    world.reconfigure(config);
}

#[when(expr = "el navegador {string} crea la organización {string}")]
async fn founds(world: &mut HttpWorld, username: String, name: String) {
    world.last = Some(send_from(world, &username, found(&name)).await);
}

#[when(expr = "un navegador sin sesión crea la organización {string}")]
async fn founds_without_session(world: &mut HttpWorld, name: String) {
    world.last = Some(send(&world.app, found(&name)).await);
}

#[then(regex = r#"^el navegador "([^"]*)" (ve|no ve) que puede crear organizaciones$"#)]
async fn knows(world: &mut HttpWorld, username: String, sees: String) {
    let call = Call::new(Method::GET, "/me".to_owned());
    let answer = send_from(world, &username, call).await;
    let may = &answer.json.unwrap()["may_found_organizations"];
    assert_eq!(*may, json!(sees == "ve"));
}
