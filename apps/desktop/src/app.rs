use std::sync::Arc;

use axum::Router;
use ceiba_http::{HttpConfig, InternalErrorHook};
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{DeliveryWaker, Ports, WebInterface};

use crate::DESKTOP_ORIGIN;

/// Builds the desktop's local-mode API and serves the web interface in front of it.
pub fn desktop_router(
    storage: &SqliteStorage,
    waker: DeliveryWaker,
    interface: WebInterface,
    hook: InternalErrorHook,
) -> Router {
    let api = ceiba_http::router(
        Arc::new(Ports::<SqliteStorage>::new(storage, waker)),
        HttpConfig {
            allowed_origins: vec![DESKTOP_ORIGIN.to_owned()],
            on_internal_error: hook,
            local_mode: true,
            ..HttpConfig::default()
        },
    );
    api.layer(axum::middleware::from_fn_with_state(
        interface,
        ceiba_wiring::serve_interface,
    ))
}
