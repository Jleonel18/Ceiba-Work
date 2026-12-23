//! Steps of the AI plugin (E14-1, E14-2, E14-3, E14-4).

use axum::http::Method;
use ceiba_ai::application::ports::ProviderError;
use ceiba_ai::domain::{Idea, IdeaKind, Reply};
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{last_json, send_json, send_without_body};

fn path(world: &HttpWorld) -> String {
    let organization = world.organization.as_ref().expect("an organization");
    format!("/organizations/{organization}/ai")
}

fn project_path(world: &HttpWorld, project: &str) -> String {
    let organization = world.organization.as_ref().expect("an organization");
    let project = &world.projects[project];
    format!("/organizations/{organization}/projects/{project}/ai")
}

#[given(expr = "que el proveedor de IA acepta la clave {string}")]
async fn accepts(world: &mut HttpWorld, key: String) {
    let provider = &world.ports.ai_provider;
    provider.accepts(&key);
    provider.answers(Reply {
        text: "Falta publicar.".to_owned(),
        ideas: Idea::new(IdeaKind::Story, "Escribir la guía", "Para quien llega.")
            .into_iter()
            .collect(),
    });
}

#[when("el proveedor de IA deja de contestar")]
async fn does_not_answer(world: &mut HttpWorld) {
    let failure = ProviderError::Unavailable("timeout".to_owned());
    world.ports.ai_provider.fails(Some(failure));
}

#[when("el proveedor de IA rechaza las preguntas")]
async fn rejects(world: &mut HttpWorld) {
    let failure = ProviderError::Rejected("status 400".to_owned());
    world.ports.ai_provider.fails(Some(failure));
}

#[when("el proveedor de IA corta la respuesta por larga")]
async fn cuts(world: &mut HttpWorld) {
    let failure = ProviderError::AnswerTooLong;
    world.ports.ai_provider.fails(Some(failure));
}

#[then(expr = "la IA leyó de la pregunta {string}")]
async fn has_read_details(world: &mut HttpWorld, text: String) {
    let (_, _, prompt) = world.ports.ai_provider.asked().pop().unwrap();
    assert!(prompt.details.contains(&text), "{}", prompt.details);
}

#[when(expr = "{string} conecta la IA con la clave {string} y el modelo {string}")]
async fn connects(world: &mut HttpWorld, browser: String, key: String, model: String) {
    let body = json!({ "key": key, "model": model });
    let path = path(world);
    world.last = Some(send_json(world, &browser, Method::PUT, path, body).await);
}

#[when(expr = "{string} cambia el modelo de la IA a {string}")]
async fn changes_model(world: &mut HttpWorld, browser: String, model: String) {
    let path = path(world);
    let body = json!({ "model": model });
    world.last = Some(send_json(world, &browser, Method::PUT, path, body).await);
}

#[when(expr = "{string} desconecta la IA")]
async fn disconnects(world: &mut HttpWorld, browser: String) {
    let path = path(world);
    world.last = Some(send_without_body(world, &browser, Method::DELETE, path).await);
}

#[when(expr = "{string} pide la IA de la organización")]
async fn shows(world: &mut HttpWorld, browser: String) {
    let path = path(world);
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} pide la IA del proyecto {string}")]
async fn shows_in_project(world: &mut HttpWorld, browser: String, project: String) {
    let path = project_path(world, &project);
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} pregunta a la IA {string} sobre el proyecto {string}")]
async fn asks(world: &mut HttpWorld, browser: String, question: String, project: String) {
    let path = project_path(world, &project);
    let body = json!({ "turns": [{ "by": "person", "text": question }] });
    world.last = Some(send_json(world, &browser, Method::POST, path, body).await);
}

#[when(expr = "{string} manda a la IA una conversación que acaba el asistente en {string}")]
async fn asks_nothing(world: &mut HttpWorld, browser: String, project: String) {
    let path = project_path(world, &project);
    let body = json!({ "turns": [
        { "by": "person", "text": "Hola" },
        { "by": "assistant", "text": "Hola", "ideas": [] },
    ] });
    world.last = Some(send_json(world, &browser, Method::POST, path, body).await);
}

#[then(expr = "la respuesta dice que contesta el modelo {string}")]
async fn model_is(world: &mut HttpWorld, model: String) {
    let answer = last_json(world);
    assert_eq!(answer["on"], json!(true));
    assert_eq!(answer["model"], json!(model));
    assert_eq!(
        answer["models"][0],
        json!({ "id": "best", "name": "Fake Best" })
    );
}

#[then("la respuesta dice que el plugin de IA no está")]
async fn plugin_off(world: &mut HttpWorld) {
    let answer = last_json(world);
    assert_eq!(answer["on"], json!(false));
    assert_eq!(answer["model"], Value::Null);
}

#[then(expr = "la respuesta de la IA es {string} con la idea {string}")]
async fn answer_is(world: &mut HttpWorld, text: String, idea: String) {
    let expected = json!({
        "text": text,
        "ideas": [{ "type": "story", "title": idea, "description": "Para quien llega." }],
        "left_out": 0,
    });
    assert_eq!(*last_json(world), expected);
}

#[then(expr = "la IA leyó {string}")]
async fn has_read(world: &mut HttpWorld, text: String) {
    let (_, _, prompt) = world.ports.ai_provider.asked().pop().unwrap();
    assert!(prompt.project.contains(&text), "{}", prompt.project);
}
