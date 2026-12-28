//! Only for the local-mode smoke test (`apps/web/smoke/local.js`, E13-1,
//! D63): it serves the desktop's local API and interface over HTTP, without
//! Tauri. It is not distributed.
//!
//! Local mode has no sign-in: every request acts as the workspace's owner.
//! So it only listens on a loopback address and refuses any request whose
//! `Host` is not that address (or `localhost`), which keeps out a page that
//! points its own domain at 127.0.0.1 (DNS rebinding). Other processes of
//! the same computer can still call it: never point `CEIBA_DATA_DIR` at the
//! desktop app's own data directory.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{
    BuiltIn, DeliveryWaker, GitHubSettings, LogFilter, LogFormat, WebInterface, install_logs,
    local_router, spawn_event_delivery, vault_with_key_file,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let filter = LogFilter::from_environment()?;
    let format = LogFormat::from_environment()?;
    install_logs(filter, format)?;
    let data_dir = required_path("CEIBA_DATA_DIR")?;
    let web_dir = required_path("CEIBA_WEB_DIR")?;
    if !web_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("CEIBA_WEB_DIR is not a directory: {}", web_dir.display()),
        )
        .into());
    }
    fs::create_dir_all(&data_dir)?;

    let address = listen_address()?;
    if !address.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("CEIBA_LISTEN must be a loopback address, got {address}"),
        )
        .into());
    }

    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;

    let listener = tokio::net::TcpListener::bind(address).await?;
    let local = listener.local_addr()?;
    let hosts: Arc<[String]> = Arc::from(vec![
        local.to_string(),
        format!("localhost:{}", local.port()),
    ]);
    let storage = SqliteStorage::open(&data_dir.join("ceiba.db"))
        .await
        .map_err(|error| io::Error::other(error.message))?;
    // No task asks GitHub on its own here: the smoke tests do not leave the
    // computer.
    let github = GitHubSettings {
        vault: vault_with_key_file(&data_dir.join("ceiba.key"))?,
        ..GitHubSettings::default()
    };
    let waker = DeliveryWaker::new();
    let delivery = spawn_event_delivery(&storage, waker.clone());
    let interface = match WebInterface::open(&web_dir) {
        Ok(interface) => interface,
        Err(error) => {
            delivery.abort();
            let _ = delivery.await;
            storage.close().await;
            return Err(error.into());
        }
    };
    let app = local_router(
        &storage,
        waker,
        BuiltIn::default(),
        github,
        interface,
        Vec::new(),
    )
    .layer(axum::middleware::from_fn(
        move |request: Request, next: Next| {
            let hosts = Arc::clone(&hosts);
            async move { only_loopback_host(&hosts, request, next).await }
        },
    ));

    println!("listening on http://{local}");
    #[cfg(unix)]
    let shutdown = async move {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    };
    #[cfg(not(unix))]
    let shutdown = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await;
    delivery.abort();
    let _ = delivery.await;
    storage.close().await;
    result?;
    Ok(())
}

/// Answers 421 to a request whose `Host` is not one of `hosts`.
async fn only_loopback_host(hosts: &[String], request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(str::to_ascii_lowercase);
    if host.is_some_and(|host| hosts.contains(&host)) {
        next.run(request).await
    } else {
        StatusCode::MISDIRECTED_REQUEST.into_response()
    }
}

fn required_path(name: &str) -> Result<PathBuf, io::Error> {
    let Some(value) = env::var_os(name).filter(|value| !value.is_empty()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{name} is required"),
        ));
    };
    Ok(PathBuf::from(value))
}

fn listen_address() -> Result<SocketAddr, io::Error> {
    let value = match env::var("CEIBA_LISTEN") {
        Ok(value) if !value.is_empty() => value,
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "CEIBA_LISTEN must not be empty",
            ));
        }
        Err(env::VarError::NotPresent) => "127.0.0.1:8090".to_owned(),
        Err(error) => {
            return Err(io::Error::other(format!(
                "could not read CEIBA_LISTEN: {error}"
            )));
        }
    };
    value.parse().map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("CEIBA_LISTEN must be a socket address: {error}"),
        )
    })
}
