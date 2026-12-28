//! What goes through the input and the output of a program, in JSON. Types
//! of its own, so that the domain knows nothing of it.
//!
//! What is read is checked with the constructors of the domain: a question
//! or an answer that they refuse is unreadable.

mod ai;
mod github;

pub(crate) use ai::{AiAnswer, AiQuestion};
pub(crate) use github::{GitHubAnswer, GitHubQuestion};

/// The detail of an answer that cannot be what it says.
const UNREADABLE: &str = "unreadable answer";
