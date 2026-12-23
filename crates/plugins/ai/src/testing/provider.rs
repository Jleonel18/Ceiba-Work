use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::application::ports::{AiProvider, KeyVault, Prompt, ProviderError, VaultError};
use crate::domain::{ApiKey, Model, ModelTier, Provider, Reply, SealedKey};

#[derive(Default)]
struct State {
    accepted: Vec<(Provider, String)>,
    /// Every key shown to each provider, accepted or not.
    seen: Vec<(Provider, String)>,
    failure: Option<ProviderError>,
    reply: Reply,
    asked: Vec<(String, Model, Prompt)>,
}

/// Providers that answer what the test says. Clones share it.
#[derive(Clone, Default)]
pub struct FakeProvider {
    state: Arc<Mutex<State>>,
}

impl std::fmt::Debug for FakeProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("FakeProvider")
    }
}

impl FakeProvider {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Claude accepts it.
    pub fn accepts(&self, key: &str) {
        self.accepts_at(Provider::Claude, key);
    }

    pub fn accepts_at(&self, provider: Provider, key: &str) {
        self.state().accepted.push((provider, key.to_owned()));
    }

    /// The keys that reached each provider.
    pub fn seen(&self) -> Vec<(Provider, String)> {
        self.state().seen.clone()
    }

    pub fn fails(&self, failure: Option<ProviderError>) {
        self.state().failure = failure;
    }

    pub fn answers(&self, reply: Reply) {
        self.state().reply = reply;
    }

    /// The key, the model and what it was told, each time it was asked.
    pub fn asked(&self) -> Vec<(String, Model, Prompt)> {
        self.state().asked.clone()
    }

    fn admit(state: &mut State, key: &ApiKey, model: Model) -> Result<(), ProviderError> {
        let shown = (model.provider, key.expose().to_owned());
        state.seen.push(shown.clone());
        match &state.failure {
            Some(failure) => Err(failure.clone()),
            None if state.accepted.contains(&shown) => Ok(()),
            None => Err(ProviderError::KeyRefused),
        }
    }
}

impl AiProvider for FakeProvider {
    fn model_name(&self, model: Model) -> &'static str {
        match model.tier {
            ModelTier::Best => "Fake Best",
            ModelTier::Balanced => "Fake Balanced",
            ModelTier::Fast => "Fake Fast",
        }
    }

    async fn check(&self, key: &ApiKey, model: Model) -> Result<(), ProviderError> {
        Self::admit(&mut self.state(), key, model)
    }

    async fn answer(
        &self,
        key: &ApiKey,
        model: Model,
        prompt: &Prompt,
    ) -> Result<Reply, ProviderError> {
        let mut state = self.state();
        Self::admit(&mut state, key, model)?;
        let asked = (key.expose().to_owned(), model, prompt.clone());
        state.asked.push(asked);
        Ok(state.reply.clone())
    }
}

/// Seals nothing: it writes down its key, the purpose and the text, turned
/// around.
#[derive(Debug, Clone, Default)]
pub struct FakeKeyVault {
    pub key: Option<String>,
}

impl KeyVault for FakeKeyVault {
    fn has_key(&self) -> bool {
        self.key.is_some()
    }

    fn seal(&self, key: &ApiKey, purpose: &str) -> Result<SealedKey, VaultError> {
        let own = self.key.as_ref().ok_or(VaultError::NoKey)?;
        let reversed: String = key.expose().chars().rev().collect();
        Ok(SealedKey::from_text(format!("{own}|{purpose}|{reversed}")))
    }

    fn open(&self, sealed: &SealedKey, purpose: &str) -> Result<ApiKey, VaultError> {
        let own = self.key.as_ref().ok_or(VaultError::NoKey)?;
        let reversed = sealed
            .as_str()
            .strip_prefix(&format!("{own}|{purpose}|"))
            .ok_or(VaultError::Unreadable)?;
        let text: String = reversed.chars().rev().collect();
        ApiKey::new(&text).ok_or(VaultError::Unreadable)
    }
}
