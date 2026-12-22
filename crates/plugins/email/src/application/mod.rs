//! Application layer of the email plugin.

pub mod ports;
mod preference;
mod send;

pub use preference::{ChangePreference, EmailSettings, PreferenceError, ViewEmailSettings};
pub use send::{Outcome, SendDue, TOO_OLD};
