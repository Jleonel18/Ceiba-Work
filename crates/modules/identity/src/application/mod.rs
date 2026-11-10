//! Application layer of the identity module: one use case per user story
//! action (input ports) plus the output ports they need.
//!
//! Authorization happens here: every use case receives the actor and checks
//! its role before touching the domain.

pub mod ports;
mod register_account;

pub use register_account::{RegisterAccount, RegisterAccountCommand, RegisterAccountError};
