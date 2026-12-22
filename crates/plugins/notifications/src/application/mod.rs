//! Use cases of the notifications plugin.

mod bell;
mod notify;
pub mod ports;

pub use bell::{BELL_SIZE, Bell, BellError, BellItem, MarkNotificationsRead, ViewBell};
pub use notify::NotifyActivity;
