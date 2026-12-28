use std::sync::Arc;

use axum::Router;
use axum::extract::Request;
use axum::http::header;
use axum::middleware::map_request;
use ceiba_http::HttpConfig;
use ceiba_storage_sql::sqlite::SqliteStorage;

use crate::{DeliveryWaker, GitHubSettings, Outside, Ports, WebInterface, serve_interface};

pub fn local_router(
    storage: &SqliteStorage,
    waker: DeliveryWaker,
    outside: impl Outside,
    github: GitHubSettings,
    interface: WebInterface,
    allowed_origins: Vec<String>,
) -> Router {
    let api = ceiba_http::router(
        Arc::new(Ports::with_github(storage, waker, outside, github)),
        HttpConfig {
            allowed_origins,
            attachment_bytes_per_organization: None,
            local_mode: true,
            ..HttpConfig::default()
        },
    );
    api.layer(axum::middleware::from_fn_with_state(
        interface,
        serve_interface,
    ))
    // Outermost, so it runs before the interface is served.
    .layer(map_request(whole_files))
}

/// The webview asks through the app's own protocol, not over a network:
/// there is nothing to save by compressing a file or by answering that it
/// did not change, and a webview may hand such an answer to the page as it
/// came. So every file goes whole and as it is (D67).
async fn whole_files(mut request: Request) -> Request {
    let headers = request.headers_mut();
    headers.remove(header::ACCEPT_ENCODING);
    headers.remove(header::IF_NONE_MATCH);
    request
}
