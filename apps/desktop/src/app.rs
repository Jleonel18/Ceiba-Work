use axum::Router;
use ceiba_http::InternalErrorHook;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{DeliveryWaker, WebInterface, local_router};

use crate::DESKTOP_ORIGIN;

/// Builds the desktop's local-mode API and serves the web interface in front of it.
pub fn desktop_router(
    storage: &SqliteStorage,
    waker: DeliveryWaker,
    interface: WebInterface,
    hook: InternalErrorHook,
) -> Router {
    local_router(
        storage,
        waker,
        interface,
        hook,
        vec![DESKTOP_ORIGIN.to_owned()],
    )
}
