use axum::Router;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{DeliveryWaker, GitHubSettings, Outside, WebInterface, local_router};

use crate::DESKTOP_ORIGIN;

/// Builds the desktop's local-mode API and serves the web interface in front of it.
pub fn desktop_router(
    storage: &SqliteStorage,
    waker: DeliveryWaker,
    outside: impl Outside,
    github: GitHubSettings,
    interface: WebInterface,
) -> Router {
    local_router(
        storage,
        waker,
        outside,
        github,
        interface,
        vec![DESKTOP_ORIGIN.to_owned()],
    )
}
