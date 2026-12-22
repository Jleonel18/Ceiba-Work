//! Steps of the personal tokens and of the assistants that connect with
//! them (E1-12, E14-7).

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::steps::{Call, header_of, last, last_json, send, send_json, send_without_body};
use crate::{AccessToken, HttpWorld};

fn path(world: &HttpWorld) -> String {
    let organization = world.organization.as_ref().expect("an organization");
    format!("/organizations/{organization}/access-tokens")
}

fn call_of(tool: &str, arguments: &str) -> Value {
    let arguments: Value = serde_json::from_str(arguments).unwrap();
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": tool, "arguments": arguments },
    })
}

#[when(expr = "{string} crea el token personal {string} con el acceso {string}")]
async fn creates(world: &mut HttpWorld, browser: String, name: String, access: String) {
    let path = path(world);
    let body = json!({ "name": name, "access": access });
    let answer = send_json(world, &browser, Method::POST, path, body).await;
    if answer.status == 201 {
        let created = answer.json.as_ref().unwrap();
        let text = |field: &str| created[field].as_str().unwrap().to_owned();
        let token = AccessToken {
            id: text("id"),
            token: text("token"),
        };
        world.access_tokens.insert(name, token);
    }
    world.last = Some(answer);
}

#[given(expr = "que {string} creó el token personal {string} con el acceso {string}")]
async fn created(world: &mut HttpWorld, browser: String, name: String, access: String) {
    creates(world, browser, name, access).await;
    assert_eq!(last(world).status, 201);
}

#[when(expr = "{string} pide sus tokens personales")]
async fn asks(world: &mut HttpWorld, browser: String) {
    let path = path(world);
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} revoca el token personal {string}")]
async fn revokes(world: &mut HttpWorld, browser: String, name: String) {
    let path = format!("{}/{}", path(world), world.access_tokens[&name].id);
    world.last = Some(send_without_body(world, &browser, Method::DELETE, path).await);
}

#[when(regex = r#"^el asistente con el token "([^"]+)" usa "([a-z_]+)" con (\{.*\})$"#)]
async fn uses(world: &mut HttpWorld, name: String, tool: String, arguments: String) {
    let authorization = format!("Bearer {}", world.access_tokens[&name].token);
    let call = Call::new(Method::POST, "/mcp")
        .with_authorization(Some(&authorization))
        .with_body(call_of(&tool, &arguments));
    world.last = Some(send(&world.app, call).await);
}

#[when(expr = "el asistente con el token {string} pide {string}")]
async fn asks_api(world: &mut HttpWorld, name: String, path: String) {
    let authorization = format!("Bearer {}", world.access_tokens[&name].token);
    let call = Call::new(Method::GET, path).with_authorization(Some(&authorization));
    world.last = Some(send(&world.app, call).await);
}

#[when(expr = "{string} manda un mensaje de MCP desde su navegador")]
async fn browser_sends(world: &mut HttpWorld, browser: String) {
    let body = call_of("list_projects", "{}");
    world.last = Some(send_json(world, &browser, Method::POST, "/mcp".to_owned(), body).await);
}

#[when("el asistente abre el canal de escucha")]
async fn listens(world: &mut HttpWorld) {
    world.last = Some(send(&world.app, Call::new(Method::GET, "/mcp")).await);
}

#[then("la respuesta trae el token")]
async fn has_token(world: &mut HttpWorld) {
    let created = last_json(world);
    assert!(!created["token"].as_str().unwrap().is_empty());
    assert_eq!(created["expires_at"], json!("2027-12-22T15:00:00Z"));
}

#[then(expr = "la respuesta trae los tokens {string}")]
async fn has_tokens(world: &mut HttpWorld, expected: String) {
    let tokens = last_json(world)["tokens"].as_array().unwrap().iter();
    let told: Vec<_> = tokens
        .map(|token| {
            let text = |field: &str| token[field].as_str().unwrap();
            format!("{} {} {}", text("name"), text("access"), text("status"))
        })
        .collect();
    assert_eq!(told.join(", "), expected);
}

#[then(expr = "la respuesta no trae el token {string}")]
async fn does_not_have_token(world: &mut HttpWorld, name: String) {
    assert!(!last(world).text.contains(&world.access_tokens[&name].token));
}

#[then("la respuesta dice que se puede conectar un asistente")]
async fn is_on(world: &mut HttpWorld) {
    assert_eq!(last_json(world)["on"], json!(true));
}

#[then("la respuesta dice que no se puede conectar un asistente")]
async fn is_off(world: &mut HttpWorld) {
    assert_eq!(last_json(world)["on"], json!(false));
}

fn told(world: &HttpWorld) -> (&str, bool) {
    assert_eq!(last(world).status, 200, "{}", last(world).text);
    let result = &last_json(world)["result"];
    (
        result["content"][0]["text"].as_str().unwrap(),
        result["isError"].as_bool().unwrap(),
    )
}

#[then(expr = "el asistente recibe {string}")]
async fn receives(world: &mut HttpWorld, expected: String) {
    let (text, failed) = told(world);
    assert!(!failed && text.contains(&expected), "{text}");
}

#[then(expr = "el asistente recibe el fallo {string}")]
async fn receives_failure(world: &mut HttpWorld, expected: String) {
    let (text, failed) = told(world);
    assert!(failed && text.contains(&expected), "{text}");
}

#[then("la respuesta pide un token de acceso")]
async fn asks_for_token(world: &mut HttpWorld) {
    assert_eq!(header_of(last(world), "www-authenticate"), Some("Bearer"));
}
