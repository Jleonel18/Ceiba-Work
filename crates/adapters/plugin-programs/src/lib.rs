//! The plugins of the desktop that are programs apart (D91, D93): GitHub and
//! AI. They are downloaded from the release of the same version of the
//! application, run only if Ceiba signed them, and are asked in JSON over
//! their standard input and output.
//!
//! The application uses [`PluginStore`], [`ProgramGitHub`] and
//! [`ProgramAi`]; the programs answer with [`serve_github`] and
//! [`serve_ai`].

mod child;
mod host;
mod serve;
pub mod sign;
mod signature;
mod store;
mod wire;

pub use host::{ProgramAi, ProgramGitHub};
pub use serve::{serve_ai, serve_github};
pub use signature::{CEIBA_KEY, ProgramKey, ceiba_key, system};
pub use store::{PROGRAM_LIMIT, PluginStore, Source};
