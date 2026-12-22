//! The adapter against a server that speaks like the API.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use ceiba_ai::application::ports::{AiProvider, Prompt, ProviderError};
use ceiba_ai::domain::{ApiKey, Idea, IdeaKind, ModelTier, Reply, Turn};
use ceiba_claude_api::{ClaudeApi, InvalidApi};
use serde_json::{Value, json};

/// Gives the answers in order, and keeps what it was sent: the head and the
/// body of each request.
struct Server {
    api: ClaudeApi,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

fn server(answers: Vec<(u16, Value)>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&asked);
    std::thread::spawn(move || {
        for (status, answer) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = Vec::new();
            let (head, length) = loop {
                let mut piece = [0; 4096];
                let read = stream.read(&mut piece).unwrap();
                bytes.extend_from_slice(&piece[..read]);
                let end = bytes.windows(4).position(|four| four == b"\r\n\r\n");
                if let Some(end) = end {
                    let head = String::from_utf8(bytes.drain(..end + 4).collect()).unwrap();
                    let head = head.to_lowercase();
                    let length = head
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "))
                        .map_or(0, |length| length.parse().unwrap());
                    break (head, length);
                }
            };
            while bytes.len() < length {
                let mut piece = [0; 4096];
                let read = stream.read(&mut piece).unwrap();
                bytes.extend_from_slice(&piece[..read]);
            }
            let body = String::from_utf8(bytes).unwrap();
            kept.lock().unwrap().push((head, body));
            let answer = answer.to_string();
            write!(
                stream,
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\nconnection: close\r\n\
                 location: https://elsewhere.example/\r\n\r\n{answer}",
                answer.len()
            )
            .unwrap();
        }
    });
    Server {
        api: ClaudeApi::at(&address).unwrap(),
        asked,
    }
}

impl Server {
    fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }
}

fn key() -> ApiKey {
    ApiKey::new("sk-ant-secret").unwrap()
}

fn prompt() -> Prompt {
    let idea = Idea::new(IdeaKind::Story, "Entrar", "Con correo").unwrap();
    Prompt {
        instructions: "Be brief.",
        project: "Project APP\n".to_owned(),
        before: vec![
            Turn::Person("Dame ideas".to_owned()),
            Turn::Assistant(Reply {
                text: "Una:".to_owned(),
                ideas: vec![idea],
            }),
        ],
        details: "Now it is today.\n".to_owned(),
        question: "¿Otra?".to_owned(),
    }
}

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
    let reply = server.api.answer(&key(), ModelTier::Best, &prompt()).await;
    let expected = Reply {
        text: "Otra:".to_owned(),
        ideas: vec![Idea::new(IdeaKind::Bug, "El icono se corta", "Así.").unwrap()],
    };
    assert_eq!(reply, Ok(expected));

    let asked = server.asked();
    let (head, body) = &asked[0];
    assert!(head.starts_with("post /v1/messages"), "{head}");
    assert!(
        head.contains("authorization: bearer sk-ant-secret\r\n"),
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
    let reply = server.api.answer(&key(), ModelTier::Fast, &prompt()).await;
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
    let reply = server.api.answer(&key(), ModelTier::Best, &prompt()).await;
    assert_eq!(reply.unwrap().text, "Sí.");
    assert_eq!(server.asked().len(), 2);
}

#[tokio::test]
async fn it_tells_why_there_is_no_answer() {
    let declined = Err(ProviderError::Declined);
    let refused = || Err(ProviderError::KeyRefused);
    let no_credit = || Err(ProviderError::NoCredit);
    for (status, answer, expected) in [
        (200, message("refusal", ""), declined),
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
        let reply = server.api.answer(&key(), ModelTier::Best, &prompt()).await;
        assert_eq!(reply, expected, "{status}");
    }
}

#[tokio::test]
async fn a_failure_is_told_without_what_was_sent() {
    let text = "the text «Entrar» is not valid";
    for (status, answer) in [
        (400, error("invalid_request_error", text)),
        (302, error("redirect", text)),
        (200, message("max_tokens", r#"{"text":"Entrar"#)),
        (200, json!("Entrar")),
    ] {
        let server = server(vec![(status, answer)]);
        let reply = server.api.answer(&key(), ModelTier::Best, &prompt()).await;
        let Err(ProviderError::Unavailable(detail)) = reply else {
            panic!("{status}: {reply:?}");
        };
        assert!(!detail.contains("Entrar"), "{detail}");
        assert!(!detail.contains("sk-ant"), "{detail}");
    }
}

#[tokio::test]
async fn too_many_questions_are_tried_once_more_and_told() {
    let busy = || (429, error("rate_limit_error", "slow down"));
    let server = server(vec![busy(), busy()]);
    let reply = server.api.answer(&key(), ModelTier::Best, &prompt()).await;
    assert_eq!(reply, Err(ProviderError::RateLimited));
}

#[tokio::test]
async fn the_key_is_checked_without_asking_anything() {
    let model = json!({
        "type": "model", "id": "claude-sonnet-5-6", "display_name": "Claude Sonnet 5.6",
        "created_at": "2026-01-01T00:00:00Z", "max_input_tokens": 1_000_000,
        "max_tokens": 128_000, "capabilities": null,
    });
    let server = server(vec![
        (200, model),
        (401, error("authentication_error", "invalid x-api-key")),
    ]);
    let checked = server.api.check(&key(), ModelTier::Balanced).await;
    assert_eq!(checked, Ok(()));
    let checked = server.api.check(&key(), ModelTier::Balanced).await;
    assert_eq!(checked, Err(ProviderError::KeyRefused));
    let (head, body) = &server.asked()[0];
    assert!(head.starts_with("get /v1/models/claude-sonnet-5-6"));
    assert_eq!(body, "");
}

#[tokio::test]
async fn nobody_there_is_not_a_refused_key() {
    let api = ClaudeApi::at("http://127.0.0.1:1").unwrap();
    let checked = api.check(&key(), ModelTier::Best).await;
    assert!(matches!(checked, Err(ProviderError::Unavailable(_))));
}

#[test]
fn only_an_address_is_an_api() {
    for address in ["", "api.anthropic.com", "ftp://a.example", "https://a?b=c"] {
        assert_eq!(ClaudeApi::at(address).err(), Some(InvalidApi), "{address}");
    }
    assert!(ClaudeApi::at("https://gateway.example/claude/").is_ok());
}
