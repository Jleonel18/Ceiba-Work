//! Application layer of the AI plugin.

mod ask;
mod brief;
mod connect;
pub mod ports;
mod view;

pub use ask::{Answer, AskAboutProject, AskError};
pub use brief::MAX_BRIEF_LENGTH;
pub use connect::{ConnectAi, ConnectError, DisconnectAi, DisconnectError};
pub use view::{AiView, ViewAi, ViewError};
