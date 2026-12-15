use std::sync::Arc;

use axum::Router;
use ceiba_http::{HttpConfig, InternalErrorHook};
use ceiba_storage_sql::sqlite::SqliteStorage;

use crate::{DeliveryWaker, Ports, WebInterface, serve_interface};

pub fn local_router(
    storage: &SqliteStorage,
    waker: DeliveryWaker,
    interface: WebInterface,
    hook: InternalErrorHook,
    allowed_origins: Vec<String>,
) -> Router {
    let api = ceiba_http::router(
        Arc::new(Ports::<SqliteStorage>::new(storage, waker)),
        HttpConfig {
            allowed_origins,
            on_internal_error: hook,
            local_mode: true,
            ..HttpConfig::default()
        },
    );
    api.layer(axum::middleware::from_fn_with_state(
        interface,
        serve_interface,
    ))
}
