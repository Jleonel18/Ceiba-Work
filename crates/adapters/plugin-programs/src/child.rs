//! What every process started from here has in common.

use tokio::process::Command;

/// The command of a child that opens no console window of its own on
/// Windows, and dies with whoever waits for it.
pub(crate) fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command.kill_on_drop(true);
    // CREATE_NO_WINDOW.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    command
}
