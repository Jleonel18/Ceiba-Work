//! The providers that speak like the chat of OpenAI (E14-8, D81): OpenAI
//! itself, Gemini and DeepSeek. What each one does its own way is in
//! [`Dialect`].

use std::time::{Duration, Instant};

use anthropic::transport::http;
use ceiba_ai::application::ports::{Prompt, ProviderError};
use ceiba_ai::domain::{ApiKey, ModelTier, Reply};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::shape;
use crate::transport::{TIMEOUT, Transport};

/// What a model may write for one answer, with what it thinks before.
const MAX_TOKENS: u32 = 16_000;

/// The same, to check a key. A model that thinks first may refuse to do it
/// with fewer; answering a greeting takes a few dozen.
const MAX_CHECK_TOKENS: u32 = 1_000;

/// Before asking again a provider that is overloaded.
const PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dialect {
    OpenAi,
    Gemini,
    DeepSeek,
}

impl Dialect {
    fn address(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Self::DeepSeek => "https://api.deepseek.com",
        }
    }

    /// The model of each tier, and its name: when a better one comes out, it
    /// changes here. DeepSeek has two: the small one is also offered
    /// thinking before it answers.
    fn model(self, tier: ModelTier) -> (&'static str, &'static str) {
        match (self, tier) {
            (Self::OpenAi, ModelTier::Best) => ("gpt-6.3-astra", "GPT-6.3 Astra"),
            (Self::OpenAi, ModelTier::Balanced) => ("gpt-6.2-sol", "GPT-6.2 Sol"),
            (Self::OpenAi, ModelTier::Fast) => ("gpt-6-luna", "GPT-6 Luna"),
            (Self::Gemini, ModelTier::Best) => ("gemini-4-carbon", "Gemini 4 Carbon"),
            (Self::Gemini, ModelTier::Balanced) => ("gemini-helium", "Gemini Helium"),
            (Self::Gemini, ModelTier::Fast) => ("gemini-3.5-flash-lite", "Gemini 3.5 Flash-Lite"),
            (Self::DeepSeek, ModelTier::Best) => ("deepseek-v4-pro", "DeepSeek V4 Pro"),
            (Self::DeepSeek, ModelTier::Balanced) => ("deepseek-flash", "DeepSeek Flash Thinking"),
            (Self::DeepSeek, ModelTier::Fast) => ("deepseek-flash", "DeepSeek Flash"),
        }
    }

    /// What every request has: the model, how much it may write and how much
    /// it thinks.
    fn body(self, tier: ModelTier, tokens: u32) -> Value {
        let mut body = json!({ "model": self.model(tier).0 });
        match self {
            Self::OpenAi => {
                body["max_completion_tokens"] = json!(tokens);
                body["reasoning_effort"] = json!("medium");
            }
            // Each of its models already thinks what suits it, and some
            // refuse to be told.
            Self::Gemini => body["max_completion_tokens"] = json!(tokens),
            Self::DeepSeek => {
                let thinks = match tier {
                    ModelTier::Best | ModelTier::Balanced => "enabled",
                    ModelTier::Fast => "disabled",
                };
                body["max_tokens"] = json!(tokens);
                body["thinking"] = json!({ "type": thinks });
            }
        }
        body
    }

    fn question(self, tier: ModelTier, prompt: &Prompt) -> Value {
        let mut body = self.body(tier, MAX_TOKENS);
        let mut system = prompt.instructions.to_string();
        body["response_format"] = match self {
            Self::OpenAi | Self::Gemini => json!({
                "type": "json_schema",
                "json_schema": { "name": "answer", "strict": true, "schema": shape::schema() },
            }),
            // It only promises that it is JSON: the shape has to be told.
            Self::DeepSeek => {
                let shape = format!(
                    "\n\nAnswer only with a JSON object, such as \
                     {{\"text\": \"…\", \"ideas\": []}}, that follows this JSON Schema: {}",
                    shape::schema()
                );
                system.push_str(&shape);
                json!({ "type": "json_object" })
            }
        };
        // The project goes before what changes with each question: a provider
        // charges less for a beginning it has just read.
        system.push_str("\n\n");
        system.push_str(&shape::project(prompt));
        let mut messages = vec![json!({ "role": "system", "content": system })];
        messages.extend(shape::conversation(prompt));
        body["messages"] = json!(messages);
        body
    }
}

#[derive(Clone)]
pub(crate) struct ChatApi {
    pub(crate) address: String,
    dialect: Dialect,
    transport: Transport,
}

/// What is read of an answer.
#[derive(Deserialize)]
struct Completion {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    finish_reason: Option<String>,
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
    refusal: Option<String>,
}

fn unavailable(what: &str) -> ProviderError {
    ProviderError::Unavailable(what.to_owned())
}

/// `Ok(None)` if the model did not manage to answer in the shape asked for.
fn read(body: &[u8]) -> Result<Option<Reply>, ProviderError> {
    let completion: Completion =
        serde_json::from_slice(body).map_err(|_| unavailable("an answer that cannot be read"))?;
    let Some(choice) = completion.choices.into_iter().next() else {
        return Err(unavailable("an answer that cannot be read"));
    };
    if choice.message.refusal.is_some_and(|text| !text.is_empty()) {
        return Err(ProviderError::Declined);
    }
    match choice.finish_reason.as_deref() {
        Some("stop") => Ok(choice.message.content.as_deref().and_then(shape::read)),
        Some("length") => Err(ProviderError::AnswerTooLong),
        Some("content_filter") => Err(ProviderError::Declined),
        _ => Err(unavailable("it stopped before the end")),
    }
}

/// Why it was refused. Its text, which may quote what was sent, is only
/// looked at, never kept.
fn refusal(status: u16, body: &[u8]) -> ProviderError {
    let body: Value = serde_json::from_slice(body).unwrap_or_default();
    // Gemini gives it inside a list.
    let error = body.get(0).unwrap_or(&body).get("error");
    let field = |name: &str| {
        let value = error.and_then(|error| error.get(name));
        value.and_then(Value::as_str).unwrap_or_default()
    };
    let text = field("message").to_lowercase();
    let spent = field("type") == "insufficient_quota"
        || field("code") == "insufficient_quota"
        || text.contains("credits are depleted");
    let detail = || format!("status {status}");
    match status {
        402 => ProviderError::NoCredit,
        429 if spent => ProviderError::NoCredit,
        429 => ProviderError::RateLimited,
        // Without permission for the model, it says that it does not exist.
        401 | 403 | 404 => ProviderError::KeyRefused,
        // What Gemini says of a key it does not know.
        400 if text.contains("api key") => ProviderError::KeyRefused,
        400 | 413 | 422 => ProviderError::Rejected(detail()),
        _ => ProviderError::Unavailable(detail()),
    }
}

impl ChatApi {
    pub(crate) fn new(dialect: Dialect, transport: Transport) -> Self {
        Self {
            address: dialect.address().to_owned(),
            dialect,
            transport,
        }
    }

    pub(crate) fn model_name(&self, tier: ModelTier) -> &'static str {
        self.dialect.model(tier).1
    }

    pub(crate) async fn check(&self, key: &ApiKey, tier: ModelTier) -> Result<(), ProviderError> {
        // Listing the models would not tell whether it answers this account.
        let mut least = self.dialect.body(tier, MAX_CHECK_TOKENS);
        least["messages"] = json!([{ "role": "user", "content": "Hi" }]);
        let start = Instant::now();
        in_time(self.ask(key, &least, start)).await.map(drop)
    }

    pub(crate) async fn answer(
        &self,
        key: &ApiKey,
        tier: ModelTier,
        prompt: &Prompt,
    ) -> Result<Reply, ProviderError> {
        if self.transport.line(key).is_full() {
            return Err(ProviderError::RateLimited);
        }
        let question = self.dialect.question(tier, prompt);
        let start = Instant::now();
        in_time(async {
            // Another try may give the shape that the first did not.
            for _ in 0..2 {
                let body = self.ask(key, &question, start).await?;
                if let Some(reply) = read(&body)? {
                    return Ok(reply);
                }
            }
            Err(unavailable("an answer without the shape asked for"))
        })
        .await
    }

    /// Asks, and once more if the provider is overloaded.
    async fn ask(
        &self,
        key: &ApiKey,
        question: &Value,
        start: Instant,
    ) -> Result<Vec<u8>, ProviderError> {
        let (status, body) = self.send(key, question, start).await?;
        let (status, body) = if matches!(status, 500 | 502 | 503) {
            tokio::time::sleep(PAUSE).await;
            self.send(key, question, start).await?
        } else {
            (status, body)
        };
        if status == 200 {
            Ok(body)
        } else {
            Err(refusal(status, &body))
        }
    }

    async fn send(
        &self,
        key: &ApiKey,
        question: &Value,
        start: Instant,
    ) -> Result<(u16, Vec<u8>), ProviderError> {
        let request = http::Request::post(format!("{}/chat/completions", self.address))
            .header("authorization", format!("Bearer {}", key.expose()))
            .header("content-type", "application/json")
            .body(question.to_string().into_bytes())
            .map_err(|_| unavailable("the question could not be sent"))?;
        let left = TIMEOUT.saturating_sub(start.elapsed());
        let answer = self.transport.line(key).run(request, left).await;
        let (parts, body) = answer
            .map_err(|_| unavailable("no connection, or it took too long"))?
            .into_parts();
        Ok((parts.status.as_u16(), body))
    }
}

/// Everything, with the wait for a place, takes that at most.
async fn in_time<T>(
    asked: impl Future<Output = Result<T, ProviderError>>,
) -> Result<T, ProviderError> {
    let answer = tokio::time::timeout(TIMEOUT, asked).await;
    answer.unwrap_or_else(|_| Err(unavailable("it took too long")))
}
