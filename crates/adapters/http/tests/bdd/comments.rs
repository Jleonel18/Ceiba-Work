//! Step definitions of the routes of comments (E4-4, D49).

use axum::http::Method;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{
    account_id_text, issue_id_of, issues_path, last_json, send_json, send_without_body,
};

fn comments_path(world: &HttpWorld, project: &str, issue: &str) -> String {
    format!("{}/{issue}/comments", issues_path(world, project))
}

/// The body of a comment as the scenario writes it: quoted text becomes the
/// `body` of the request; anything else is sent as it is, so that the
/// scenarios of a malformed request can send any JSON.
fn comment_body(text: &str) -> Value {
    if text.starts_with('{') {
        serde_json::from_str(text).unwrap_or(Value::Null)
    } else {
        let body = text.trim_matches('"');
        json!({ "body": body })
    }
}

#[given(expr = "que el reloj avanza un segundo")]
async fn clock_advances(world: &mut HttpWorld) {
    world.ports.clock.advance(std::time::Duration::from_secs(1));
}

// Writing a comment.

#[when(
    regex = r#"^"([^"]+)" comenta en el proyecto "([^"]+)" en la tarea "([^"]+)" con el cuerpo (.+)$"#
)]
async fn comments(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
    body: String,
) {
    let issue = issue_id_of(world, &issue);
    let path = comments_path(world, &project, &issue);
    world.last = Some(send_json(world, &username, Method::POST, path, comment_body(&body)).await);
}

#[given(
    regex = r#"^que "([^"]+)" comentó en el proyecto "([^"]+)" en la tarea "([^"]+)" con el cuerpo (.+)$"#
)]
async fn commented(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
    body: String,
) {
    comments(world, username, project, issue, body).await;
}

#[when(
    expr = "{string} comenta en el proyecto {string} en la tarea {string} con un cuerpo de {int} caracteres"
)]
async fn comments_with_long_body(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
    characters: usize,
) {
    let issue = issue_id_of(world, &issue);
    let path = comments_path(world, &project, &issue);
    let body = json!({ "body": "a".repeat(characters) });
    world.last = Some(send_json(world, &username, Method::POST, path, body).await);
}

#[when(
    regex = r#"^"([^"]+)" comenta en el proyecto "([^"]+)" en la tarea con el identificador "([^"]+)" con el cuerpo (.+)$"#
)]
async fn comments_with_issue_id(
    world: &mut HttpWorld,
    username: String,
    project: String,
    issue: String,
    body: String,
) {
    let path = comments_path(world, &project, &issue);
    world.last = Some(send_json(world, &username, Method::POST, path, comment_body(&body)).await);
}

// Reading the comments.

#[when(expr = "{string} consulta los comentarios del proyecto {string} de la tarea {string}")]
async fn lists_comments(world: &mut HttpWorld, username: String, project: String, issue: String) {
    let issue = issue_id_of(world, &issue);
    let path = comments_path(world, &project, &issue);
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
}

// The answers.

#[then(expr = "el comentario de la respuesta es de {string} con el cuerpo {string}")]
async fn answer_comment(world: &mut HttpWorld, username: String, body: String) {
    let author = account_id_text(world, &username).await;
    let json = last_json(world);
    assert_eq!(json["author_id"], json!(author));
    assert_eq!(json["body"], json!(body));
    assert!(json["comment_id"].is_string(), "{json}");
    assert!(json["issue_id"].is_string(), "{json}");
}

#[then(expr = "el comentario de la respuesta lleva la fecha {string}")]
async fn answer_comment_date(world: &mut HttpWorld, date: String) {
    assert_eq!(last_json(world)["created_at"], json!(date));
}

#[then(expr = "la respuesta trae estos comentarios:")]
async fn answer_has_comments(world: &mut HttpWorld, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let comments = last_json(world)["comments"]
        .as_array()
        .expect("a list of comments")
        .clone();
    let mut seen = Vec::new();
    for comment in &comments {
        let author = comment["author_id"].as_str().expect("an author");
        let mut known = None;
        for name in ["ana", "luis", "sara"] {
            if author == account_id_text(world, name).await {
                known = Some(name);
                break;
            }
        }
        let author = known.unwrap_or_else(|| panic!("an author nobody expected: {author}"));
        seen.push(vec![
            author.to_owned(),
            comment["body"].as_str().expect("a body").to_owned(),
        ]);
    }
    assert_eq!(seen, rows[1..].to_vec());
}
