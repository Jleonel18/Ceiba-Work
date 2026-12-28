//! The names of the models, for people. Apart from who asks, so that they
//! are there without the `ask` feature.

use ceiba_ai::domain::{Model, ModelTier, Provider};

/// The name of that model today. It changes together with the identifier
/// that each provider is asked with.
pub fn model_name(model: Model) -> &'static str {
    match (model.provider, model.tier) {
        (Provider::Claude, ModelTier::Best) => "Claude Opus 5.6",
        (Provider::Claude, ModelTier::Balanced) => "Claude Sonnet 5.6",
        (Provider::Claude, ModelTier::Fast) => "Claude Haiku 5.5",
        (Provider::OpenAi, ModelTier::Best) => "GPT-6.3 Astra",
        (Provider::OpenAi, ModelTier::Balanced) => "GPT-6.2 Sol",
        (Provider::OpenAi, ModelTier::Fast) => "GPT-6 Luna",
        (Provider::Gemini, ModelTier::Best) => "Gemini 4 Carbon",
        (Provider::Gemini, ModelTier::Balanced) => "Gemini Helium",
        (Provider::Gemini, ModelTier::Fast) => "Gemini 3.5 Flash-Lite",
        (Provider::DeepSeek, ModelTier::Best) => "DeepSeek V4 Pro",
        (Provider::DeepSeek, ModelTier::Balanced) => "DeepSeek Flash Thinking",
        (Provider::DeepSeek, ModelTier::Fast) => "DeepSeek Flash",
    }
}
