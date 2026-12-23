//! Asks Claude what the AI plugin needs (E14, D76), with the official
//! client of its API and the key of each organization.

mod transport;

use std::fmt;
use std::time::Instant;

use anthropic::error::{ApiErrorKind, ErrorCode};
use anthropic::{ApiError, CallError, Client};
use ceiba_ai::application::ports::{AiProvider, Prompt, ProviderError};
use ceiba_ai::domain::{ApiKey, Idea, IdeaKind, MAX_TITLE_LENGTH, ModelTier, Reply, Turn};
use serde::Deserialize;
use serde_json::{Value, json};

use transport::{Line, Transport};

/// The API of Anthropic.
pub const CLAUDE_API: &str = "https://api.anthropic.com";

/// What a model may write for one answer, with what it thinks before.
const MAX_TOKENS: u32 = 16_000;

/// A question that a safety filter stops is asked to another model, which
/// the API picks.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// The address of an API cannot be one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidApi;

/// The API of Claude, or a gateway that speaks like it.
#[derive(Clone)]
pub struct ClaudeApi {
    address: String,
    transport: Transport,
}

impl fmt::Debug for ClaudeApi {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClaudeApi")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl Default for ClaudeApi {
    fn default() -> Self {
        Self::with_address(CLAUDE_API.to_owned())
    }
}

/// The model of each tier: when a better one comes out, it changes here.
fn model(tier: ModelTier) -> &'static str {
    match tier {
        ModelTier::Best => "claude-opus-5-6",
        ModelTier::Balanced => "claude-sonnet-5-6",
        ModelTier::Fast => "claude-haiku-5-5",
    }
}

impl ClaudeApi {
    /// The API at that address, such as `https://api.anthropic.com`.
    pub fn at(address: &str) -> Result<Self, InvalidApi> {
        let address = address.trim_end_matches('/');
        let uri: ureq::http::Uri = address.parse().map_err(|_| InvalidApi)?;
        let known = matches!(uri.scheme_str(), Some("https" | "http"));
        if !known || uri.host().is_none_or(str::is_empty) || uri.query().is_some() {
            return Err(InvalidApi);
        }
        Ok(Self::with_address(address.to_owned()))
    }

    fn with_address(address: String) -> Self {
        Self {
            address,
            transport: Transport::new(),
        }
    }

    /// The client with that key, and with nothing of the environment: a key
    /// of whoever runs the server is never used for an organization.
    fn client(&self, key: &ApiKey, line: Line) -> Result<Client, ProviderError> {
        Client::builder()
            .api_key(key.expose())
            .base_url(&self.address)
            .http_client(line)
            .timeout(transport::TIMEOUT)
            // For everything, retries and waits included: what used it all up
            // is not sent, and paid, again.
            .total_timeout(transport::TIMEOUT)
            .max_retries(1)
            .max_redirects(0)
            .build()
            .map_err(|error| ProviderError::Unavailable(error.to_string()))
    }
}

/// The type of an error and the identifier of its request, never its text:
/// it may quote what was sent.
fn detail(error: &ApiError) -> String {
    format!(
        "status {}, type {}, request {}",
        error.status().as_u16(),
        error.error_type().map_or("unknown", |kind| kind.as_str()),
        error.request_id().unwrap_or("unknown"),
    )
}

fn failure(error: &CallError) -> ProviderError {
    let CallError::Api(error) = error else {
        let what = match error {
            CallError::Timeout(_) => "it took too long",
            CallError::Connection(_) => "no connection",
            CallError::Decode(_) => "an answer that cannot be read",
            _ => "the question could not be sent",
        };
        return ProviderError::Unavailable(what.to_owned());
    };
    let spent = matches!(
        error.error_code(),
        Some(ErrorCode::ContractSpendLimitReached | ErrorCode::EnforcedSpendLimitReached)
    ) || error.error_type().map(|kind| kind.as_str()) == Some("billing_error")
        // Without credit it is a bad request that only its text tells.
        || error.message().is_some_and(|text| text.contains("credit balance"));
    match error.kind() {
        _ if spent => ProviderError::NoCredit,
        ApiErrorKind::PaymentRequired => ProviderError::NoCredit,
        // Without permission for the model, it says that it does not exist.
        ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied | ApiErrorKind::NotFound => {
            ProviderError::KeyRefused
        }
        ApiErrorKind::RateLimit => ProviderError::RateLimited,
        ApiErrorKind::BadRequest | ApiErrorKind::ContentTooLarge => {
            ProviderError::Rejected(detail(error))
        }
        _ => ProviderError::Unavailable(detail(error)),
    }
}

fn schema() -> Value {
    let kinds = IdeaKind::ALL.map(IdeaKind::id);
    let title = format!("One short line, of {MAX_TITLE_LENGTH} characters at most");
    json!({
        "type": "object",
        "properties": {
            "text": { "type": "string", "description": "The answer, in Markdown" },
            "ideas": {
                "type": "array",
                "description": "The issues you propose to create; empty if none was asked for",
                "items": {
                    "type": "object",
                    "properties": {
                        "type": { "type": "string", "enum": kinds },
                        "title": { "type": "string", "description": title },
                        "description": { "type": "string", "description": "In Markdown" },
                    },
                    "required": ["type", "title", "description"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["text", "ideas"],
        "additionalProperties": false,
    })
}

/// An earlier answer, in the shape the model gives them.
fn said(reply: &Reply) -> String {
    let ideas = reply.ideas.iter().map(|idea| {
        json!({
            "type": idea.kind.id(),
            "title": idea.title,
            "description": idea.description,
        })
    });
    json!({ "text": reply.text, "ideas": ideas.collect::<Vec<_>>() }).to_string()
}

/// The body of a question. It is written here, and not with the types of
/// the client: they know every feature of the API, and only reading them
/// weighs several megabytes (D76).
fn question(tier: ModelTier, prompt: &Prompt) -> Value {
    let mut messages: Vec<_> = prompt
        .before
        .iter()
        .map(|turn| match turn {
            Turn::Person(text) => json!({ "role": "user", "content": text }),
            Turn::Assistant(reply) => json!({ "role": "assistant", "content": said(reply) }),
        })
        .collect();
    let last = format!(
        "<details>\n{}</details>\n\n{}",
        prompt.details, prompt.question
    );
    messages.push(json!({ "role": "user", "content": last }));
    let project = format!("<project>\n{}</project>", prompt.project);
    let mut body = json!({
        "model": model(tier),
        "max_tokens": MAX_TOKENS,
        // The project goes before what changes with each question, so that
        // the next one pays less for it.
        "system": [
            { "type": "text", "text": prompt.instructions },
            { "type": "text", "text": project, "cache_control": { "type": "ephemeral" } },
        ],
        "messages": messages,
        "output_config": {
            "effort": "medium",
            "format": { "type": "json_schema", "schema": schema() },
        },
    });
    if falls_back(tier) {
        body["fallbacks"] = json!("default");
    }
    body
}

/// The fast model has no other to pass a question to.
fn falls_back(tier: ModelTier) -> bool {
    match tier {
        ModelTier::Best | ModelTier::Balanced => true,
        ModelTier::Fast => false,
    }
}

/// What is read of an answer: the kinds of block it does not know, such as
/// what the model thought, have no text here.
#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Vec<Block>,
    stop_reason: Option<String>,
}

#[derive(Deserialize)]
struct Block {
    r#type: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Written {
    text: String,
    ideas: Vec<WrittenIdea>,
}

#[derive(Deserialize)]
struct WrittenIdea {
    r#type: String,
    title: String,
    description: String,
}

/// `Ok(None)` if the model did not manage to answer in the shape asked for.
fn read(message: &Message) -> Result<Option<Reply>, ProviderError> {
    match message.stop_reason.as_deref() {
        Some("end_turn") => {}
        Some("refusal") => return Err(ProviderError::Declined),
        Some("max_tokens") => return Err(ProviderError::AnswerTooLong),
        Some("schema_enforcement_failed") => return Ok(None),
        other => {
            let detail = format!("it stopped because of {}", other.unwrap_or("nothing"));
            return Err(ProviderError::Unavailable(detail));
        }
    }
    let mut blocks = message.content.iter().rev();
    let text = blocks
        .find(|block| block.r#type == "text")
        .and_then(|block| block.text.as_deref());
    let written: Option<Written> = text.and_then(|text| serde_json::from_str(text).ok());
    Ok(written.map(|written| Reply {
        text: written.text,
        ideas: written
            .ideas
            .iter()
            .filter_map(|idea| {
                Idea::new(
                    IdeaKind::from_id(&idea.r#type)?,
                    &idea.title,
                    &idea.description,
                )
            })
            .collect(),
    }))
}

impl AiProvider for ClaudeApi {
    fn model_name(&self, tier: ModelTier) -> &'static str {
        match tier {
            ModelTier::Best => "Claude Opus 5.6",
            ModelTier::Balanced => "Claude Sonnet 5.6",
            ModelTier::Fast => "Claude Haiku 5.5",
        }
    }

    async fn check(&self, key: &ApiKey, tier: ModelTier) -> Result<(), ProviderError> {
        // Reading what the model is would not tell whether it answers this
        // account.
        let least = json!({
            "model": model(tier),
            "max_tokens": 1,
            "messages": [{ "role": "user", "content": "Hi" }],
        });
        let client = self.client(key, self.transport.line(key))?;
        let asked = client.post::<Value>("/v1/messages").json_body(&least).await;
        asked.map(drop).map_err(|error| failure(&error))
    }

    async fn answer(
        &self,
        key: &ApiKey,
        tier: ModelTier,
        prompt: &Prompt,
    ) -> Result<Reply, ProviderError> {
        let line = self.transport.line(key);
        if line.is_full() {
            return Err(ProviderError::RateLimited);
        }
        let client = self.client(key, line)?;
        let question = question(tier, prompt);
        let start = Instant::now();
        // Another try may give the shape that the first did not.
        for _ in 0..2 {
            let left = transport::TIMEOUT.saturating_sub(start.elapsed());
            let asked = client.post::<Value>("/v1/messages").total_timeout(left);
            let mut asked = asked.json_body(&question);
            if falls_back(tier) {
                asked = asked.header("anthropic-beta", FALLBACK_BETA);
            }
            let message = asked.await.map_err(|error| failure(&error))?;
            let message = Message::deserialize(message).map_err(|_| {
                ProviderError::Unavailable("an answer that cannot be read".to_owned())
            })?;
            if let Some(reply) = read(&message)? {
                return Ok(reply);
            }
        }
        let detail = "an answer without the shape asked for".to_owned();
        Err(ProviderError::Unavailable(detail))
    }
}
