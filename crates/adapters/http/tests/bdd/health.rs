//! Acceptance steps for the liveness and readiness probes (D65).

use cucumber::{given, then, when};
use serde_json::json;

use crate::HttpWorld;
use crate::logs::request_line as last_request_line;
use crate::steps::{last, request_line, send_without_body};

const BROWSER: &str = "navegador";

#[given("que la base de datos no responde")]
async fn database_does_not_answer(world: &mut HttpWorld) {
    world.ports.health.fail("connection refused (scenario)");
}

#[then(expr = "el servidor responde {int} con la salud {string}")]
async fn server_answers_health(world: &mut HttpWorld, status: u16, result: String) {
    let answer = last(world);
    assert_eq!(answer.status, status, "{}", answer.text);
    assert_eq!(
        answer.json,
        Some(json!({ "status": result })),
        "{}",
        answer.text
    );
}

#[then(regex = r#"^el cuerpo de la respuesta es exactamente (.*)$"#)]
async fn response_body_is_exact(world: &mut HttpWorld, body: String) {
    assert_eq!(last(world).text, body);
}

#[then(expr = "la línea de la petición tiene el detalle {string} y la respuesta no")]
async fn request_logs_detail_not_response(world: &mut HttpWorld, detail: String) {
    let line = last_request_line(world);
    let message = line
        .field("error.message")
        .unwrap_or_else(|| panic!("the request line has no error.message: {line:?}"));
    assert!(message.contains(&detail), "{line:?}");
    assert!(!last(world).text.contains(&detail), "{}", last(world).text);
}

#[when(expr = "un navegador sin sesión envía {int} veces {string}")]
async fn anonymous_browser_sends_many(world: &mut HttpWorld, count: usize, line: String) {
    let (method, path) = request_line(&line);
    world.simultaneous.clear();
    for _ in 0..count {
        let answer = send_without_body(world, BROWSER, method.clone(), path.clone()).await;
        world.simultaneous.push(answer);
    }
}
