//! `ceiba-server`: reads the configuration from the environment, builds the
//! runtime and runs the server, or, with `undo-migration <number>`, undoes
//! the latest migration of its database, or, with `backup` and `restore`,
//! keeps and brings back its data, or, with `test-email`, tries its mail
//! server. Everything else lives in the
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

    // The logs first, so everything after reaches them (D64). A wrong
    // level stops the server, like any other wrong variable.
    let filter = match ceiba_wiring::LogFilter::from_environment() {
        Ok(filter) => filter,
        Err(error) => {
            eprintln!("ceiba-server: {error}");
            return ExitCode::FAILURE;
        }
    };
    let format = match ceiba_wiring::LogFormat::from_environment() {
        Ok(format) => format,
        Err(error) => {
            eprintln!("ceiba-server: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = ceiba_wiring::install_logs(filter, format) {
        eprintln!("ceiba-server: cannot install the logs: {error}");
        return ExitCode::FAILURE;
    }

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
        ceiba_server::Command::Backup(file) => {
            runtime.block_on(ceiba_server::back_up(&config, file))
        }
        ceiba_server::Command::Restore(file) => {
            runtime.block_on(ceiba_server::restore(&config, &file))
        }
        ceiba_server::Command::TestEmail(address) => {
            runtime.block_on(ceiba_server::test_email(&config, &address))
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // A failure that stops the server is an `error` and ends the
            // process (D64). If the logs leave it out (`CEIBA_LOG=off`), it
            // still reaches the standard error: it never ends in silence.
            if tracing::enabled!(tracing::Level::ERROR) {
                tracing::error!(error.message = %error, "the server stopped with an error");
            } else {
                eprintln!("ceiba-server: {error}");
            }
            ExitCode::FAILURE
        }
    }
}
