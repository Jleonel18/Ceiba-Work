//! Serves the web interface (D31) from the same origin as the API, so the
//! session cookie `SameSite=Strict` travels without CORS (D27).
//!
//! The interface is a directory built with `trunk build --release`
//! (`apps/web/dist`), given in `CEIBA_WEB_DIR`. Any `GET` outside the API
//! that names a file of it gets that file; any other path without an
//! extension is a route of the interface (`/projects/…`) and gets its
//! `index.html`. Everything under the API prefix goes to the API untouched.
//!
//! Every file goes with the interface's Content-Security-Policy (D61): only
//! this origin's scripts, styles, images, fonts and connections, plus the
//! scripts Trunk writes inside `index.html`, allowed by their hash.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ceiba_http::API_PREFIX;
use sha2::{Digest as _, Sha256};

const INDEX: &str = "index.html";

/// The directory of the built interface, checked at startup.
#[derive(Debug, Clone)]
pub struct WebInterface {
    dir: Arc<PathBuf>,
    /// The Content-Security-Policy of its files (D61), read from its
    /// `index.html` once, at startup.
    policy: HeaderValue,
}

impl WebInterface {
    /// Fails if `dir` is not a directory with an `index.html`: a typo in
    /// `CEIBA_WEB_DIR` stops the server instead of serving a blank page.
    ///
    /// The directory is kept resolved (`canonicalize`), so every file served
    /// can be checked to really lie inside it. The scripts of its
    /// `index.html` are read now, for the Content-Security-Policy: a new
    /// build of the interface is served after a restart.
    pub fn open(dir: &Path) -> io::Result<Self> {
        let index = dir.join(INDEX);
        if !index.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} has no {INDEX}", dir.display()),
            ));
        }
        let page = std::fs::read_to_string(&index)?;
        let hashes: Vec<String> = inline_scripts(&page).into_iter().map(script_hash).collect();
        let policy = HeaderValue::from_str(&content_security_policy(&hashes, None))
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        Ok(Self {
            dir: Arc::new(dir.canonicalize()?),
            policy,
        })
    }

    /// The real path of `relative`, if it is a file inside the directory.
    /// A symbolic link that leads outside it counts as missing, so a stray
    /// link in a deployment never serves a file of the machine.
    async fn resolve(&self, relative: &Path) -> Option<PathBuf> {
        let real = tokio::fs::canonicalize(self.dir.join(relative))
            .await
            .ok()?;
        let inside = real.starts_with(self.dir.as_path());
        let file = tokio::fs::metadata(&real)
            .await
            .is_ok_and(|metadata| metadata.is_file());
        (inside && file).then_some(real)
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

/// The Content-Security-Policy of the interface (D61). `script_hashes` are
/// the scripts written inside the page, and `api_origin` the API's when it
/// is not the page's own (D59). `apps/web/nginx.conf` sends the same one.
pub(crate) fn content_security_policy(
    script_hashes: &[String],
    api_origin: Option<&str>,
) -> String {
    let mut scripts = vec!["'self'", "'wasm-unsafe-eval'"];
    scripts.extend(script_hashes.iter().map(String::as_str));
    let mut connect = vec!["'self'"];
    connect.extend(api_origin);
    [
        "default-src 'none'".to_owned(),
        format!("script-src {}", scripts.join(" ")),
        "style-src 'self'".to_owned(),
        // `data:`: the arrow of the selects is an SVG inside the CSS.
        "img-src 'self' data:".to_owned(),
        "font-src 'self'".to_owned(),
        format!("connect-src {}", connect.join(" ")),
        "base-uri 'none'".to_owned(),
        "form-action 'self'".to_owned(),
        "frame-ancestors 'none'".to_owned(),
    ]
    .join("; ")
}

/// The texts of the scripts written inside the page (without `src`), as the
/// browser hashes them: everything between the tags.
fn inline_scripts(page: &str) -> Vec<&str> {
    let mut scripts = Vec::new();
    let mut rest = page;
    while let Some(start) = rest.find("<script") {
        let after = &rest[start..];
        let Some(open_end) = after.find('>') else {
            break;
        };
        let open_tag = &after[..open_end];
        let body = &after[open_end + 1..];
        let Some(close) = body.find("</script>") else {
            break;
        };
        if !open_tag.contains(" src=") {
            scripts.push(&body[..close]);
        }
        rest = &body[close..];
    }
    scripts
}

/// The source of a script for `script-src`: `'sha256-…'`.
fn script_hash(script: &str) -> String {
    format!(
        "'sha256-{}'",
        BASE64.encode(Sha256::digest(script.as_bytes()))
    )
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
    let file = match interface.resolve(&relative).await {
        Some(file) => file,
        // A route of the interface: the page decides what it shows.
        None if relative.extension().is_none() => match interface.resolve(Path::new(INDEX)).await {
            Some(index) => index,
            None => return StatusCode::NOT_FOUND.into_response(),
        },
        None => return StatusCode::NOT_FOUND.into_response(),
    };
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
    headers.insert(header::CONTENT_SECURITY_POLICY, interface.policy.clone());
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

    #[cfg(unix)]
    #[tokio::test]
    async fn a_link_that_leads_outside_is_not_served() {
        let (dir, router) = interface();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.txt"), "secret").unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("secret.txt"),
            dir.path().join("export.txt"),
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("fonts")).unwrap();
        std::fs::write(dir.path().join("fonts/a.woff2"), "font").unwrap();
        std::os::unix::fs::symlink(dir.path().join("fonts/a.woff2"), dir.path().join("b.woff2"))
            .unwrap();

        let (status, _, _) = get_text(router.clone(), "/export.txt").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        // A link that stays inside is still served.
        let (status, body, _) = get_text(router, "/b.woff2").await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "font"));
    }

    #[test]
    fn the_scripts_inside_the_page_are_read_as_the_browser_hashes_them() {
        let page = "<head><script type=\"module\">\nimport init from '/a.js';\n</script>\
                    <script src=\"/b.js\"></script><script>one()</script></head>";
        assert_eq!(
            inline_scripts(page),
            vec!["\nimport init from '/a.js';\n", "one()"]
        );
        // The example of the CSP specification.
        assert_eq!(
            script_hash("alert('Hello, world.');"),
            "'sha256-qznLcsROx4GACP2dm0UCKCzCG+HiZ1guq6ZZDob/Tng='"
        );
    }

    #[test]
    fn the_policy_allows_only_this_origin_and_the_page_scripts() {
        assert_eq!(
            content_security_policy(&["'sha256-a'".to_owned()], None),
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval' 'sha256-a'; \
             style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; \
             base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
        );
        assert!(
            content_security_policy(&[], Some("https://api.example.com"))
                .contains("connect-src 'self' https://api.example.com;")
        );
    }

    /// The interface served apart, by nginx (D59), sends the same policy:
    /// `apps/web/Dockerfile` puts the hashes and the API's origin in place
    /// of the two markers.
    #[test]
    fn nginx_sends_the_same_policy() {
        let conf = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/nginx.conf"),
        )
        .unwrap();
        let expected =
            content_security_policy(&["__SCRIPT_HASHES__".to_owned()], Some("__API_ORIGIN__"));
        assert!(
            conf.contains(&format!(
                "add_header Content-Security-Policy \"{expected}\" always;"
            )),
            "apps/web/nginx.conf does not send: {expected}"
        );
    }

    #[tokio::test]
    async fn every_file_goes_with_the_policy_of_the_page_scripts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("index.html"),
            "<html><script type=\"module\">alert('Hello, world.');</script></html>",
        )
        .unwrap();
        let interface = WebInterface::open(dir.path()).unwrap();
        let router = Router::new().layer(axum::middleware::from_fn_with_state(
            interface,
            serve_interface,
        ));
        let response = router
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let policy = response.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .to_owned();
        assert!(
            policy.contains(
                "script-src 'self' 'wasm-unsafe-eval' \
                 'sha256-qznLcsROx4GACP2dm0UCKCzCG+HiZ1guq6ZZDob/Tng=';"
            ),
            "{policy}"
        );
    }

    #[test]
    fn a_directory_without_index_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(WebInterface::open(dir.path()).is_err());
    }
}
