//! Asks the providers of artificial intelligence what the AI plugin needs
//! (E14, D76, D81), each with the key of the organization that chose it.
//!
//! Without the `ask` feature only the names of the models remain, for who
//! asks through a program apart and carries no HTTPS of its own (D91).

#[cfg(feature = "ask")]
mod chat;
#[cfg(feature = "ask")]
mod claude;
mod names;
#[cfg(feature = "ask")]
mod shape;
#[cfg(feature = "ask")]
mod transport;

#[cfg(feature = "ask")]
use std::fmt;

#[cfg(feature = "ask")]
use ceiba_ai::application::ports::{AiProvider, Prompt, ProviderError};
pub use ceiba_ai::domain::Provider;
#[cfg(feature = "ask")]
use ceiba_ai::domain::{ApiKey, Model, Reply};
pub use names::model_name;

#[cfg(feature = "ask")]
use chat::{ChatApi, Dialect};
#[cfg(feature = "ask")]
use claude::ClaudeApi;
#[cfg(feature = "ask")]
use transport::Transport;

/// The address of an API cannot be one.
#[cfg(feature = "ask")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidApi;

/// Every provider an organization can choose.
#[cfg(feature = "ask")]
#[derive(Clone)]
pub struct AiProviders {
    claude: ClaudeApi,
    openai: ChatApi,
    gemini: ChatApi,
    deepseek: ChatApi,
}

#[cfg(feature = "ask")]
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

#[cfg(feature = "ask")]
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

#[cfg(feature = "ask")]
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

#[cfg(feature = "ask")]
impl AiProvider for AiProviders {
    fn model_name(&self, model: Model) -> &'static str {
        model_name(model)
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
