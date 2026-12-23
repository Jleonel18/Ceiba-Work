use std::fmt;

use ceiba_kernel::{Id, Timestamp};

use super::{AccountId, OrganizationId};

/// The key of the organization at the provider. A secret: it has no
/// `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// `None` if it cannot be one: empty, too long, or with anything that
    /// is not visible ASCII.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let valid =
            (1..=512).contains(&text.len()) && text.chars().all(|letter| letter.is_ascii_graphic());
        valid.then(|| Self(text.to_owned()))
    }

    /// The text, only to show it to the provider or to seal it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// A key as it is stored: nobody reads it without the key of the
/// installation, which is not in the database.
#[derive(Clone, PartialEq, Eq)]
pub struct SealedKey(String);

impl SealedKey {
    pub fn from_text(text: String) -> Self {
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SealedKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SealedKey(..)")
    }
}

/// How capable, and how expensive, the model that answers is. Which model
/// each one is, the provider says: a newer one takes its place without
/// anyone choosing again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTier {
    /// The one that understands best.
    Best,
    Balanced,
    /// The fastest and cheapest.
    Fast,
}

impl ModelTier {
    pub const ALL: [Self; 3] = [Self::Best, Self::Balanced, Self::Fast];

    /// The name it is stored and sent with.
    pub fn id(self) -> &'static str {
        match self {
            Self::Best => "best",
            Self::Balanced => "balanced",
            Self::Fast => "fast",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.id() == id)
    }
}

/// Who has the models: each organization connects the one whose key it has
/// (E14-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Claude,
    OpenAi,
    Gemini,
    DeepSeek,
}

impl Provider {
    /// In the order they are offered.
    pub const ALL: [Self; 4] = [Self::Claude, Self::OpenAi, Self::Gemini, Self::DeepSeek];

    /// The name it is stored and sent with.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenAi => "openai",
            Self::Gemini => "gemini",
            Self::DeepSeek => "deepseek",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.id() == id)
    }
}

/// What answers: a model of a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub provider: Provider,
    pub tier: ModelTier,
}

/// The provider an organization is connected with: one at most.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub organization_id: OrganizationId,
    pub key: SealedKey,
    pub model: Model,
    pub connected_by: AccountId,
    pub connected_at: Timestamp,
}

/// An organization was connected, or its provider, its key or its model
/// was changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiConnected {
    pub event_id: Id,
    /// By whom and when, too.
    pub connection: Connection,
}

impl AiConnected {
    /// The name of the event, as it is stored.
    pub const NAME: &'static str = "AiConnected";
}

/// An organization was disconnected, and its key deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiDisconnected {
    pub event_id: Id,
    pub organization_id: OrganizationId,
    pub account_id: AccountId,
    pub occurred_at: Timestamp,
}

impl AiDisconnected {
    /// The name of the event, as it is stored.
    pub const NAME: &'static str = "AiDisconnected";
}
