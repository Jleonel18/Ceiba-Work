//! Claude, against a server that speaks like its API.

#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(feature = "ask")]

mod common;

use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ceiba_ai::application::ports::{AiProvider, ProviderError};
use ceiba_ai::domain::{ApiKey, Idea, IdeaKind, Model, ModelTier, Provider, Reply};
use ceiba_ai_providers::{AiProviders, InvalidApi};
use common::{key, prompt, server};
use serde_json::{Value, json};

/// The API at that address, and its three models.
fn api(address: &str) -> AiProviders {
    let api = AiProviders::default();
    api.with(Provider::Claude, address).unwrap()
}

const fn claude(tier: ModelTier) -> Model {
    Model {
        provider: Provider::Claude,
        tier,
    }
}

const BEST: Model = claude(ModelTier::Best);
const BALANCED: Model = claude(ModelTier::Balanced);
const FAST: Model = claude(ModelTier::Fast);

fn message(stop: &str, text: &str) -> Value {
    json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude",
        "content": [
            { "type": "thinking", "thinking": "", "signature": "abc" },
            { "type": "text", "text": text, "citations": null },
        ],
        "stop_reason": stop, "stop_sequence": null,
        "usage": { "input_tokens": 1, "output_tokens": 1 },
    })
}

fn error(kind: &str, text: &str) -> Value {
    json!({
        "type": "error", "request_id": "req_1",
        "error": { "type": kind, "message": text },
    })
}

#[tokio::test]
async fn it_asks_with_the_key_and_reads_the_answer_and_the_ideas() {
    let written = json!({
        "text": "Otra:",
        "ideas": [
            { "type": "bug", "title": " El icono\nse corta ", "description": "Así." },
            { "type": "task", "title": " ", "description": "Sin título." },
        ],
    });
    let server = server(vec![(200, message("end_turn", &written.to_string()))]);
    let reply = api(&server.address).answer(&key(), BEST, &prompt()).await;
    let expected = Reply {
        text: "Otra:".to_owned(),
        ideas: vec![Idea::new(IdeaKind::Bug, "El icono se corta", "Así.").unwrap()],
    };
    assert_eq!(reply, Ok(expected));

    let asked = server.asked();
    let (head, body) = &asked[0];
    assert!(head.starts_with("post /v1/messages"), "{head}");
    assert!(
        head.contains("authorization: bearer sk-secret\r\n"),
        "{head}"
    );
    assert!(head.contains("server-side-fallback-2026-07-01"), "{head}");
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["model"], "claude-opus-5-6");
    assert_eq!(body["fallbacks"], "default");
    assert_eq!(body["output_config"]["effort"], "medium");
    assert_eq!(body["output_config"]["format"]["type"], "json_schema");
    assert_eq!(body["system"][0]["text"], "Be brief.");
    let project = &body["system"][1];
    assert_eq!(project["text"], "<project>\nProject APP\n</project>");
    assert_eq!(project["cache_control"]["type"], "ephemeral");
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 3);
    assert!(messages[1].to_string().contains("Entrar"));
    assert!(messages[2].to_string().contains("¿Otra?"));
    assert!(messages[2].to_string().contains("Now it is today."));
}

#[tokio::test]
async fn the_fast_model_has_no_other_to_fall_back_to() {
    let written = r#"{"text":"Sí.","ideas":[]}"#;
    let server = server(vec![(200, message("end_turn", written))]);
    let reply = api(&server.address).answer(&key(), FAST, &prompt()).await;
    assert_eq!(reply.unwrap().text, "Sí.");
    let (head, body) = &server.asked()[0];
    assert!(!head.contains("fallback"));
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["model"], "claude-haiku-5-5");
    assert!(body.get("fallbacks").is_none());
}

#[tokio::test]
async fn an_answer_without_its_shape_is_asked_once_more() {
    let written = r#"{"text":"Sí.","ideas":[]}"#;
    let server = server(vec![
        (200, message("schema_enforcement_failed", r#"{"text":"#)),
        (200, message("end_turn", written)),
    ]);
    let reply = api(&server.address).answer(&key(), BEST, &prompt()).await;
    assert_eq!(reply.unwrap().text, "Sí.");
    assert_eq!(server.asked().len(), 2);
}

#[tokio::test]
async fn it_tells_why_there_is_no_answer() {
    let declined = Err(ProviderError::Declined);
    let refused = || Err(ProviderError::KeyRefused);
    let no_credit = || Err(ProviderError::NoCredit);
    let cut = Err(ProviderError::AnswerTooLong);
    for (status, answer, expected) in [
        (200, message("refusal", ""), declined),
        (200, message("max_tokens", r#"{"text":"Entrar"#), cut),
        (401, error("authentication_error", "invalid"), refused()),
        (403, error("permission_error", "no"), refused()),
        (404, error("not_found_error", "model"), refused()),
        (402, error("billing_error", "pay"), no_credit()),
        (
            400,
            error("invalid_request_error", "Your credit balance is too low"),
            no_credit(),
        ),
    ] {
        let server = server(vec![(status, answer)]);
        let reply = api(&server.address).answer(&key(), BEST, &prompt()).await;
        assert_eq!(reply, expected, "{status}");
    }
}

#[tokio::test]
async fn a_failure_is_told_without_what_was_sent() {
    let text = "the text «Entrar» is not valid";
    for (status, answer) in [
        (400, error("invalid_request_error", text)),
        (302, error("redirect", text)),
        (200, json!("Entrar")),
    ] {
        let server = server(vec![(status, answer)]);
        let reply = api(&server.address).answer(&key(), BEST, &prompt()).await;
        // Only a bad request will never be accepted.
        let detail = match reply {
            Err(ProviderError::Rejected(detail)) if status == 400 => detail,
            Err(ProviderError::Unavailable(detail)) if status != 400 => detail,
            _ => panic!("{status}: {reply:?}"),
        };
        assert!(!detail.contains("Entrar"), "{detail}");
        assert!(!detail.contains("sk-ant"), "{detail}");
    }
}

#[tokio::test]
async fn too_many_questions_are_tried_once_more_and_told() {
    let busy = || (429, error("rate_limit_error", "slow down"));
    let server = server(vec![busy(), busy()]);
    let reply = api(&server.address).answer(&key(), BEST, &prompt()).await;
    assert_eq!(reply, Err(ProviderError::RateLimited));
}

#[tokio::test]
async fn it_does_not_wait_longer_than_an_answer_may_take() {
    let mut busy = error("rate_limit_error", "slow down");
    busy["retry_after"] = json!(600);
    let server = server(vec![(429, busy)]);
    let key = key();
    let prompt = prompt();
    let api = api(&server.address);
    let asked = api.answer(&key, BEST, &prompt);
    let reply = tokio::time::timeout(Duration::from_secs(10), asked).await;
    assert_eq!(reply, Ok(Err(ProviderError::RateLimited)));
}

#[tokio::test]
async fn the_key_is_checked_with_the_least_question() {
    let server = server(vec![
        (200, message("max_tokens", "H")),
        (401, error("authentication_error", "invalid x-api-key")),
        (400, error("invalid_request_error", "data retention")),
    ]);
    let checked = api(&server.address).check(&key(), BALANCED).await;
    assert_eq!(checked, Ok(()));
    let checked = api(&server.address).check(&key(), BALANCED).await;
    assert_eq!(checked, Err(ProviderError::KeyRefused));
    let checked = api(&server.address).check(&key(), BEST).await;
    assert!(matches!(checked, Err(ProviderError::Rejected(_))));
    let (head, body) = &server.asked()[0];
    assert!(head.starts_with("post /v1/messages"));
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["model"], "claude-sonnet-5-6");
    assert_eq!(body["max_tokens"], 1);
}

/// The connections of a server that never answers; `None` once it closes.
type Open = Arc<Mutex<Option<Vec<TcpStream>>>>;

/// Accepts every question and answers none, until its connections are
/// taken away.
fn silent() -> (AiProviders, Open) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let open: Open = Arc::new(Mutex::new(Some(Vec::new())));
    let kept = Arc::clone(&open);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if let Some(open) = kept.lock().unwrap().as_mut() {
                open.push(stream.unwrap());
            }
        }
    });
    (api(&address), open)
}

#[tokio::test]
async fn one_key_does_not_take_the_places_of_the_others() {
    let (api, open) = silent();
    let count = || open.lock().unwrap().as_ref().unwrap().len();
    let ask = |key: ApiKey| {
        let api = api.clone();
        tokio::spawn(async move { api.answer(&key, BEST, &prompt()).await })
    };
    let asked: Vec<_> = (0..40).map(|_| ask(key())).collect();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(count(), 8);
    // Whoever stops waiting does not free the place.
    for one in &asked {
        one.abort();
    }
    let again = ask(key()).await.unwrap();
    assert_eq!(again, Err(ProviderError::RateLimited));
    let other = ask(ApiKey::new("sk-ant-other").unwrap());
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(count(), 9);
    // Without its connections, what was waiting fails at once.
    drop(open.lock().unwrap().take());
    let other = other.await.unwrap();
    assert!(matches!(other, Err(ProviderError::Unavailable(_))));
}

#[tokio::test]
async fn nobody_there_is_not_a_refused_key() {
    let api = api("http://127.0.0.1:1");
    let checked = api.check(&key(), BEST).await;
    assert!(matches!(checked, Err(ProviderError::Unavailable(_))));
}

#[test]
fn only_an_address_is_an_api() {
    for address in ["", "api.anthropic.com", "ftp://a.example", "https://a?b=c"] {
        let api = AiProviders::default().with(Provider::Claude, address);
        assert_eq!(api.err(), Some(InvalidApi), "{address}");
    }
    api("https://gateway.example/claude/");
}
