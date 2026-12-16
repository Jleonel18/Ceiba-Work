use std::sync::Arc;

use axum::Router;
use ceiba_http::HttpConfig;
use ceiba_storage_sql::sqlite::SqliteStorage;

use crate::{DeliveryWaker, Ports, WebInterface, serve_interface};

pub fn local_router(
    storage: &SqliteStorage,
    waker: DeliveryWaker,
    interface: WebInterface,
    allowed_origins: Vec<String>,
) -> Router {
    let api = ceiba_http::router(
        Arc::new(Ports::<SqliteStorage>::new(storage, waker)),
        HttpConfig {
            allowed_origins,
            local_mode: true,
            ..HttpConfig::default()
        },
    );
    api.layer(axum::middleware::from_fn_with_state(
        interface,
        serve_interface,
    ))
}
