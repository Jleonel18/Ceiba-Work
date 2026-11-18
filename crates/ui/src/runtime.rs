//! Carries out the commands of the screens.

use crate::app::{Command, Msg};
use crate::gateway::Gateway;
use crate::storage::Storage;

/// Runs one command and answers the message that reports its outcome, if
/// it has one (remembering a project answers nothing).
pub async fn perform<G: Gateway, S: Storage>(
    gateway: &G,
    storage: &S,
    command: Command,
) -> Option<Msg> {
    let _ = (gateway, storage, command);
    todo!("carry out the command")
}
