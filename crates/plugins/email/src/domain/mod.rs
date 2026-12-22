//! Domain of the email plugin.

mod message;
mod news;
mod preference;
mod references;

pub use message::{MAX_TOLD, Message, compose, trial};
pub use news::{News, What};
pub use preference::Preference;
pub use references::{AccountId, OrganizationId};
