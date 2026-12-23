//! Domain of the AI plugin.

mod connection;
mod conversation;
mod project;
mod references;

pub use connection::{
    AiConnected, AiDisconnected, ApiKey, Connection, Model, ModelTier, Provider, SealedKey,
};
pub use conversation::{
    Conversation, ConversationViolation, Idea, IdeaKind, MAX_QUESTION_LENGTH, MAX_TITLE_LENGTH,
    MAX_TURNS, Reply, Turn,
};
pub use project::{Comment, Issue, Project, Sprint};
pub use references::{AccountId, OrganizationId, ProjectId};
