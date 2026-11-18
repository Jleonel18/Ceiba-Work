//! Serves the web interface (D31) from the same origin as the API, so the
//! session cookie `SameSite=Strict` travels without CORS (D27).
//!
//! The interface is a directory built with `trunk build --release`
//! (`apps/web/dist`), given in `CEIBA_WEB_DIR`. Any `GET` outside the API
//! that names a file of it gets that file; any other path without an
//! extension is a route of the interface (`/projects/…`) and gets its
//! `index.html`. Everything under the API prefix goes to the API untouched.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use ceiba_http::API_PREFIX;

const INDEX: &str = "index.html";

/// The directory of the built interface, checked at startup.
#[derive(Debug, Clone)]
pub struct WebInterface {
    dir: Arc<PathBuf>,
}

impl WebInterface {
    /// Fails if `dir` is not a directory with an `index.html`: a typo in
    /// `CEIBA_WEB_DIR` stops the server instead of serving a blank page.
    pub fn open(dir: &Path) -> io::Result<Self> {
        let index = dir.join(INDEX);
        if !index.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} has no {INDEX}", dir.display()),
            ));
        }
        Ok(Self {
            dir: Arc::new(dir.to_path_buf()),
        })
    }
}

/// The file a request path names, relative to the directory, or `None` if
/// the path tries to leave it or names a hidden file.
fn relative_file(path: &str) -> Option<PathBuf> {
    let relative = path.trim_start_matches('/');
    if relative.is_empty() {
        return Some(PathBuf::from(INDEX));
    }
    if relative.contains('\\') || relative.contains('\0') {
        return None;
    }
    let candidate = PathBuf::from(relative);
    let clean = candidate.components().all(|component| match component {
        Component::Normal(part) => !part.to_string_lossy().starts_with('.'),
        _ => false,
    });
    clean.then_some(candidate)
}

fn content_type(file: &Path) -> &'static str {
    match file.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        // Needed to compile the module while it downloads.
        Some("wasm") => "application/wasm",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    }
}

fn is_api(path: &str) -> bool {
    path == API_PREFIX || path.starts_with(&format!("{API_PREFIX}/"))
}

/// Middleware in front of the API: answers the files of the interface and
/// passes everything else on.
pub async fn serve_interface(
    State(interface): State<WebInterface>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    let readable = request.method() == Method::GET || request.method() == Method::HEAD;
    if !readable || is_api(path) {
        return next.run(request).await;
    }
    let Some(relative) = relative_file(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut file = interface.dir.join(&relative);
    let is_route = relative.extension().is_none();
    if !tokio::fs::metadata(&file)
        .await
        .is_ok_and(|metadata| metadata.is_file())
    {
        if !is_route {
            return StatusCode::NOT_FOUND.into_response();
        }
        // A route of the interface: the page decides what it shows.
        file = interface.dir.join(INDEX);
    }
    let body = match tokio::fs::read(&file).await {
        Ok(body) => body,
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };
    let head = request.method() == Method::HEAD;
    let mut response = if head {
        Response::new(Body::empty())
    } else {
        Response::new(Body::from(body))
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(content_type(&file)),
    );
    // The files keep their names from one build to the next, so the
    // browser asks again each time; an unchanged file is cheap.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    response
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use axum::Router;
    use axum::routing::get;
    use tower::ServiceExt;

    use super::*;

    #[test]
    fn paths_stay_inside_the_directory() {
        assert_eq!(relative_file("/"), Some(PathBuf::from("index.html")));
        assert_eq!(
            relative_file("/fonts/a.woff2"),
            Some(PathBuf::from("fonts/a.woff2"))
        );
        assert_eq!(relative_file("/../etc/passwd"), None);
        assert_eq!(relative_file("/fonts/../../x"), None);
        assert_eq!(relative_file("/.env"), None);
        assert_eq!(relative_file("/a\\b"), None);
        assert_eq!(
            relative_file("//etc/passwd"),
            Some(PathBuf::from("etc/passwd"))
        );
    }

    fn interface() -> (tempfile::TempDir, Router) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("index.html"), "<html>page</html>").unwrap();
        std::fs::write(dir.path().join("app.wasm"), "wasm").unwrap();
        let interface = WebInterface::open(dir.path()).unwrap();
        let router = Router::new()
            .route("/api/v1/me", get(|| async { "api" }))
            .layer(axum::middleware::from_fn_with_state(
                interface,
                serve_interface,
            ));
        (dir, router)
    }

    async fn get_text(router: Router, path: &str) -> (StatusCode, String, Option<String>) {
        let response = router
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let kind = response
            .headers()
            .get(header::CONTENT_TYPE)
            .map(|value| value.to_str().unwrap().to_owned());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap(), kind)
    }

    #[tokio::test]
    async fn serves_files_routes_and_leaves_the_api_alone() {
        let (_dir, router) = interface();
        let (status, body, kind) = get_text(router.clone(), "/app.wasm").await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "wasm"));
        assert_eq!(kind.as_deref(), Some("application/wasm"));

        let (status, body, _) = get_text(router.clone(), "/projects/0190").await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, "<html>page</html>")
        );

        let (status, _, _) = get_text(router.clone(), "/missing.js").await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, body, _) = get_text(router, "/api/v1/me").await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "api"));
    }

    #[test]
    fn a_directory_without_index_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(WebInterface::open(dir.path()).is_err());
    }
}
