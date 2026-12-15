//! The user interface of Ceiba Work, shared by the web and the desktop (D31).
//!
//! The screens are plain state machines (D34): [`App::update`] takes a
//! [`Msg`] (something the person did, or the answer to a call) and returns
//! the [`Command`]s to carry out, which [`perform`] runs against the
//! [`Gateway`] and the browser's [`Storage`]. Nothing here draws: the views
//! read this state and send messages, so the behaviour of every screen is
//! tested natively, without a browser, against a fake gateway.

pub mod app;
pub mod clipboard;
pub mod gateway;
pub mod language;
pub mod runtime;
pub mod screens;
pub mod storage;

pub use app::{App, Command, Msg, Route, Screen, Session, Ticket};
pub use clipboard::Clipboard;
pub use gateway::{Gateway, Mode, NewWorkspace, ServerInfo};
pub use language::Language;
pub use runtime::perform;
pub use storage::Storage;
