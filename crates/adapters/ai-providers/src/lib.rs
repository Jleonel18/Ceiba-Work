//! Asks the providers of artificial intelligence what the AI plugin needs
//! (E14, D76, D81), each with the key of the organization that chose it.

mod chat;
mod claude;
mod shape;
mod transport;

use std::fmt;

use ceiba_ai::application::ports::{AiProvider, Prompt, ProviderError};
pub use ceiba_ai::domain::Provider;
use ceiba_ai::domain::{ApiKey, Model, Reply};

use chat::{ChatApi, Dialect};
use claude::ClaudeApi;
use transport::Transport;

/// The address of an API cannot be one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidApi;

/// Every provider an organization can choose.
#[derive(Clone)]
pub struct AiProviders {
    claude: ClaudeApi,
    openai: ChatApi,
    gemini: ChatApi,
    deepseek: ChatApi,
}

impl fmt::Debug for AiProviders {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AiProviders")
            .field("claude", &self.claude.address)
            .field("openai", &self.openai.address)
            .field("gemini", &self.gemini.address)
            .field("deepseek", &self.deepseek.address)
            .finish()
    }
}

impl Default for AiProviders {
    fn default() -> Self {
        // One for all of them: the places are of the server, and not of each
        // provider.
        let transport = Transport::new();
        let chat = |dialect| ChatApi::new(dialect, transport.clone());
        Self {
            openai: chat(Dialect::OpenAi),
            gemini: chat(Dialect::Gemini),
            deepseek: chat(Dialect::DeepSeek),
            claude: ClaudeApi {
                address: claude::ADDRESS.to_owned(),
                transport,
            },
        }
    }
}

impl AiProviders {
    /// With that provider at another address, such as that of a gateway that
    /// speaks like it.
    pub fn with(mut self, provider: Provider, address: &str) -> Result<Self, InvalidApi> {
        let address = address.trim_end_matches('/');
        let uri: ureq::http::Uri = address.parse().map_err(|_| InvalidApi)?;
        let known = matches!(uri.scheme_str(), Some("https" | "http"));
        if !known || uri.host().is_none_or(str::is_empty) || uri.query().is_some() {
            return Err(InvalidApi);
        }
        let place = match provider {
            Provider::Claude => &mut self.claude.address,
            Provider::OpenAi => &mut self.openai.address,
            Provider::Gemini => &mut self.gemini.address,
            Provider::DeepSeek => &mut self.deepseek.address,
        };
        address.clone_into(place);
        Ok(self)
    }

    /// The one that speaks like OpenAI, if it is one of them.
    fn chat(&self, provider: Provider) -> Option<&ChatApi> {
        match provider {
            Provider::Claude => None,
            Provider::OpenAi => Some(&self.openai),
            Provider::Gemini => Some(&self.gemini),
            Provider::DeepSeek => Some(&self.deepseek),
        }
    }
}

impl AiProvider for AiProviders {
    fn model_name(&self, model: Model) -> &'static str {
        match self.chat(model.provider) {
            Some(api) => api.model_name(model.tier),
            None => claude::model_name(model.tier),
        }
    }

    async fn check(&self, key: &ApiKey, model: Model) -> Result<(), ProviderError> {
        match self.chat(model.provider) {
            Some(api) => api.check(key, model.tier).await,
            None => self.claude.check(key, model.tier).await,
        }
    }

    async fn answer(
        &self,
        key: &ApiKey,
        model: Model,
        prompt: &Prompt,
    ) -> Result<Reply, ProviderError> {
        match self.chat(model.provider) {
            Some(api) => api.answer(key, model.tier, prompt).await,
            None => self.claude.answer(key, model.tier, prompt).await,
        }
    }
}
