//! OpenAI, Gemini and DeepSeek (E14-8), against a server that speaks like
//! them.

#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(feature = "ask")]

mod common;

use ceiba_ai::application::ports::{AiProvider, ProviderError};
use ceiba_ai::domain::{Idea, IdeaKind, Model, ModelTier, Provider, Reply};
use ceiba_ai_providers::AiProviders;
use common::{key, prompt, server};
use serde_json::{Value, json};

const CHATS: [Provider; 3] = [Provider::OpenAi, Provider::Gemini, Provider::DeepSeek];

fn api(provider: Provider, address: &str) -> AiProviders {
    AiProviders::default().with(provider, address).unwrap()
}

fn best(provider: Provider) -> Model {
    let tier = ModelTier::Best;
    Model { provider, tier }
}

fn completion(finish: &str, message: &Value) -> Value {
    json!({
        "id": "1", "object": "chat.completion", "model": "x",
        "choices": [{ "index": 0, "finish_reason": finish, "message": message }],
        "usage": { "prompt_tokens": 1, "completion_tokens": 1 },
    })
}

fn said(finish: &str, text: &str) -> Value {
    completion(finish, &json!({ "role": "assistant", "content": text }))
}

fn error(kind: &str, text: &str) -> Value {
    json!({ "error": { "type": kind, "code": null, "message": text } })
}

#[tokio::test]
async fn each_one_is_asked_its_own_way_and_answers_the_same() {
    let written = json!({
        "text": "Otra:",
        "ideas": [{ "type": "bug", "title": "El icono se corta", "description": "Así." }],
    });
    for provider in CHATS {
        let server = server(vec![(200, said("stop", &written.to_string()))]);
        let api = api(provider, &server.address);
        let reply = api.answer(&key(), best(provider), &prompt()).await;
        let expected = Reply {
            text: "Otra:".to_owned(),
            ideas: vec![Idea::new(IdeaKind::Bug, "El icono se corta", "Así.").unwrap()],
        };
        assert_eq!(reply, Ok(expected), "{provider:?}");

        let (head, body) = &server.asked()[0];
        assert!(head.starts_with("post /chat/completions "), "{head}");
        assert!(
            head.contains("authorization: bearer sk-secret\r\n"),
            "{head}"
        );
        let body: Value = serde_json::from_str(body).unwrap();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 4);
        let system = messages[0]["content"].as_str().unwrap();
        assert!(system.starts_with("Be brief."));
        assert!(system.ends_with("<project>\nProject APP\n</project>"));
        assert!(messages[2].to_string().contains("Entrar"));
        assert!(messages[3].to_string().contains("¿Otra?"));
        let format = &body["response_format"];
        match provider {
            Provider::DeepSeek => {
                assert_eq!(body["model"], "deepseek-v4-pro");
                assert_eq!(body["max_tokens"], 16_000);
                assert_eq!(body["thinking"]["type"], "enabled");
                assert_eq!(*format, json!({ "type": "json_object" }));
                assert!(system.contains("JSON Schema: {"), "{system}");
            }
            _ => {
                assert_eq!(body["max_completion_tokens"], 16_000);
                assert_eq!(format["type"], "json_schema");
                assert_eq!(format["json_schema"]["strict"], true);
                assert_eq!(format["json_schema"]["schema"]["type"], "object");
                assert!(!system.contains("JSON"));
            }
        }
    }
}

#[tokio::test]
async fn the_key_is_checked_with_the_model_chosen() {
    for (provider, tier, model) in [
        (Provider::OpenAi, ModelTier::Best, "gpt-6.3-astra"),
        (Provider::OpenAi, ModelTier::Balanced, "gpt-6.2-sol"),
        (Provider::OpenAi, ModelTier::Fast, "gpt-6-luna"),
        (Provider::Gemini, ModelTier::Best, "gemini-4-carbon"),
        (Provider::Gemini, ModelTier::Balanced, "gemini-helium"),
        (Provider::Gemini, ModelTier::Fast, "gemini-3.5-flash-lite"),
        (Provider::DeepSeek, ModelTier::Balanced, "deepseek-flash"),
        (Provider::DeepSeek, ModelTier::Fast, "deepseek-flash"),
    ] {
        // It answered, even if it was cut.
        let server = server(vec![(200, said("length", ""))]);
        let api = api(provider, &server.address);
        let checked = api.check(&key(), Model { provider, tier }).await;
        assert_eq!(checked, Ok(()));
        let body: Value = serde_json::from_str(&server.asked()[0].1).unwrap();
        assert_eq!(body["model"], model);
        if provider == Provider::DeepSeek {
            let thinks = tier == ModelTier::Balanced;
            let expected = if thinks { "enabled" } else { "disabled" };
            assert_eq!(body["thinking"]["type"], expected);
        }
    }
}

#[tokio::test]
async fn it_tells_why_there_is_no_answer() {
    let text = "about «Entrar» with sk-secret";
    let refusal = json!({ "role": "assistant", "content": null, "refusal": "No." });
    // Gemini gives its errors inside a list.
    let gemini = |text| json!([{ "error": { "code": 400, "message": text, "status": "X" } }]);
    let rejected = |status| ProviderError::Rejected(format!("status {status}"));
    for (status, answer, expected) in [
        (
            200,
            completion("stop", &refusal),
            Some(ProviderError::Declined),
        ),
        (
            200,
            said("content_filter", ""),
            Some(ProviderError::Declined),
        ),
        (
            200,
            said("length", "{\"te"),
            Some(ProviderError::AnswerTooLong),
        ),
        (200, said("aborted", ""), None),
        (200, json!("Entrar"), None),
        (401, error("x", text), Some(ProviderError::KeyRefused)),
        (403, error("x", text), Some(ProviderError::KeyRefused)),
        (404, error("x", text), Some(ProviderError::KeyRefused)),
        (
            400,
            gemini("Please pass a valid API key"),
            Some(ProviderError::KeyRefused),
        ),
        (400, gemini(text), Some(rejected(400))),
        (422, error("x", text), Some(rejected(422))),
        (402, error("x", text), Some(ProviderError::NoCredit)),
        (
            429,
            error("insufficient_quota", text),
            Some(ProviderError::NoCredit),
        ),
        (
            429,
            gemini("Your prepayment credits are depleted."),
            Some(ProviderError::NoCredit),
        ),
        (
            429,
            error("requests", text),
            Some(ProviderError::RateLimited),
        ),
        (302, error("x", text), None),
        (504, error("x", text), None),
    ] {
        let server = server(vec![(status, answer.clone())]);
        let api = api(Provider::OpenAi, &server.address);
        let reply = api
            .answer(&key(), best(Provider::OpenAi), &prompt())
            .await
            .unwrap_err();
        match (&reply, expected) {
            (ProviderError::Unavailable(detail), None) => {
                assert!(!detail.contains("Entrar") && !detail.contains("secret"));
            }
            (_, Some(expected)) => assert_eq!(reply, expected, "{status} {answer}"),
            _ => panic!("{status} {answer}: {reply:?}"),
        }
    }
}

#[tokio::test]
async fn it_asks_once_more_if_it_was_overloaded_or_without_the_shape() {
    let good = || said("stop", r#"{"text":"Sí.","ideas":[]}"#);
    for first in [(503, error("x", "overloaded")), (200, said("stop", "   "))] {
        let server = server(vec![first, (200, good())]);
        let api = api(Provider::DeepSeek, &server.address);
        let reply = api
            .answer(&key(), best(Provider::DeepSeek), &prompt())
            .await;
        assert_eq!(reply.unwrap().text, "Sí.");
        assert_eq!(server.asked().len(), 2);
    }
    let server = server(vec![(200, said("stop", "")), (200, said("stop", ""))]);
    let api = api(Provider::DeepSeek, &server.address);
    let reply = api
        .answer(&key(), best(Provider::DeepSeek), &prompt())
        .await;
    assert!(matches!(reply, Err(ProviderError::Unavailable(_))));
}

#[tokio::test]
async fn nobody_there_is_not_a_refused_key() {
    let api = api(Provider::Gemini, "http://127.0.0.1:1");
    let checked = api.check(&key(), best(Provider::Gemini)).await;
    assert!(matches!(checked, Err(ProviderError::Unavailable(_))));
}

#[test]
fn every_model_has_a_name_of_its_own() {
    let api = AiProviders::default();
    let mut names: Vec<_> = Provider::ALL
        .into_iter()
        .flat_map(|provider| ModelTier::ALL.map(|tier| Model { provider, tier }))
        .map(|model| api.model_name(model))
        .collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 12);
}
