//! AI plugin (E14, D76): asks a model about a project, with the key of the
//! organization, for summaries, answers and ideas for stories.
//!
//! It is a plugin, not a module: it works only for the organizations that
//! chose it, and it reaches the rest of Ceiba only through the port
//! [`application::ports::Core`], which `ceiba-integration` implements with
//! the use cases of the modules. The model reads what the person who asks
//! may see, and changes nothing: an idea becomes an issue only when the
//! person creates it. Conversations are not stored.

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
