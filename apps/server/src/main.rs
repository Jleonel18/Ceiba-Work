//! `ceiba-server`: reads the configuration from the environment, builds the
//! runtime and runs the server, or, with `undo-migration <number>`, undoes
//! the latest migration of its database. Everything else lives in the
//! library.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match ceiba_server::command_from(&args) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("ceiba-server: {error}");
            return ExitCode::FAILURE;
        }
    };
    // A value that is not valid Unicode is read lossily, so it fails its own
    // check with a clear message instead of passing for unset.
    let config = match ceiba_server::config_from(|name| {
        std::env::var_os(name).map(|value| value.to_string_lossy().into_owned())
    }) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ceiba-server: {error}");
            return ExitCode::FAILURE;
        }
    };

    // Multi-threaded on purpose, never current-thread: password checks hand
    // their worker over with `block_in_place` (`YieldingPasswordHasher`).
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("ceiba-server: cannot start the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };

    let done = match command {
        ceiba_server::Command::Serve => runtime.block_on(ceiba_server::run(config)),
        ceiba_server::Command::UndoMigration(version) => {
            runtime.block_on(ceiba_server::undo_migration(&config, version))
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ceiba-server: {error}");
            ExitCode::FAILURE
        }
    }
}
