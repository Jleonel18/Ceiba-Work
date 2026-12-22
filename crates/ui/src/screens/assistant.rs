//! The part of «Mi cuenta» to connect an AI assistant: the personal tokens
//! and how to use a new one (E1-12, E14-7, D73).

use crate::app::Ticket;
use crate::gateway::{AccessLevel, AccessTokenInfo, AccessTokens, Failure, NewAccessToken};
use crate::screens::account::Loadable;

/// What is wrong with the name of a new token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenNameError {
    Missing,
    /// Too long, or with something other than visible text.
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistantNotice {
    /// The token of this name no longer lets anyone in.
    Revoked(String),
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assistant {
    pub(crate) tokens: Loadable<AccessTokens>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) name: String,
    pub(crate) access: AccessLevel,
    pub(crate) name_error: Option<TokenNameError>,
    pub(crate) creating: Option<Ticket>,
    /// The only time its text is seen.
    pub(crate) created: Option<NewAccessToken>,
    pub(crate) copied: bool,
    pub(crate) revoking: Option<(Ticket, AccessTokenInfo)>,
    pub(crate) notice: Option<AssistantNotice>,
}

impl Assistant {
    /// Whether there is anything to show: the organization uses the plugin,
    /// or it could not be known.
    pub fn is_shown(&self) -> bool {
        match &self.tokens {
            Loadable::Loading => false,
            Loadable::Failed => true,
            Loadable::Loaded(tokens) => tokens.on,
        }
    }

    pub fn tokens(&self) -> &Loadable<AccessTokens> {
        &self.tokens
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn access(&self) -> AccessLevel {
        self.access
    }

    pub fn name_error(&self) -> Option<TokenNameError> {
        self.name_error
    }

    pub fn is_creating(&self) -> bool {
        self.creating.is_some()
    }

    pub fn created(&self) -> Option<&NewAccessToken> {
        self.created.as_ref()
    }

    /// Where any assistant connects.
    pub fn address(&self) -> Option<&str> {
        self.tokens.loaded().map(|tokens| tokens.address.as_str())
    }

    /// What to run to connect Claude Code with the new token.
    pub fn command(&self) -> Option<String> {
        let created = self.created.as_ref()?;
        Some(format!(
            "claude mcp add --transport http ceiba {} --header \"Authorization: Bearer {}\"",
            self.address()?,
            created.token
        ))
    }

    /// Whether the command on screen was copied.
    pub fn is_copied(&self) -> bool {
        self.copied
    }

    pub fn is_revoking(&self, id: &str) -> bool {
        self.revoking
            .as_ref()
            .is_some_and(|(_, token)| token.id == id)
    }

    pub fn notice(&self) -> Option<&AssistantNotice> {
        self.notice.as_ref()
    }
}
