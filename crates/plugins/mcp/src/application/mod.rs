//! What the plugin does: answers the messages of an assistant.

mod arguments;
pub mod ports;
mod protocol;
mod serve;
mod tools;

pub use protocol::{Answer, AnswerStatus, Incoming};
pub use serve::{Serve, ServeError, changes_something};
