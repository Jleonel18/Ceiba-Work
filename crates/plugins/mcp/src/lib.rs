//! MCP plugin (E14-7, D73): the assistant of a person, such as Claude Code,
//! sees their projects and works on their issues through the Model Context
//! Protocol, in their name and with their permissions.
//!
//! It is a plugin, not a module: it works only for the organizations that
//! chose it, and it reaches the rest of Ceiba only through the port
//! [`application::ports::Core`], which `ceiba-integration` implements with
//! the use cases of the modules. It keeps nothing.
//!
//! - [`application::Serve`] answers one message of a client;
//! - `protocol` is how messages are written, in the revisions with and
//!   without the opening `initialize`;
//! - `tools` is what an assistant can do. What the assistant reads is in
//!   English: people never see it.

pub mod application;
pub mod domain;
