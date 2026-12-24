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
//!
//! The browser keeps each file and asks whether it changed (`ETag`,
//! `If-None-Match`): an unchanged one is not sent again. Texts and the
//! WebAssembly module travel compressed (gzip) to whoever accepts it.

use std::collections::HashMap;
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use axum::body::Body;
use axum::body::Bytes;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ceiba_http::API_PREFIX;
use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest as _, Sha256};

const INDEX: &str = "index.html";

/// The directory of the built interface, checked at startup.
#[derive(Debug, Clone)]
pub struct WebInterface {
    dir: Arc<PathBuf>,
    /// The Content-Security-Policy of its files (D61), read from its
    /// `index.html` once, at startup.
    policy: HeaderValue,
    /// What was prepared of each file served, by its real path: as many
    /// entries as files the directory has, at most.
    prepared: Arc<Mutex<HashMap<PathBuf, Prepared>>>,
}

/// What tells one content of a file from the next without reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: Option<SystemTime>,
}

/// What is worked out once from the content of a file, until it changes.
#[derive(Debug, Clone)]
struct Prepared {
    stamp: Stamp,
    /// The SHA-256 of the content, for its `ETag`.
    hash: Arc<str>,
    /// The content compressed, if its type is worth it and it got smaller.
    gzip: Option<Bytes>,
}

impl Prepared {
    fn of(content: &[u8], stamp: Stamp, compress: bool) -> io::Result<Self> {
        let gzip = if compress {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(content)?;
            Some(encoder.finish()?).filter(|gzip| gzip.len() < content.len())
        } else {
            None
        };
        Ok(Self {
            stamp,
            hash: BASE64.encode(Sha256::digest(content)).into(),
            gzip: gzip.map(Bytes::from),
        })
    }
}

/// A file ready to be answered, in one of its two forms.
struct Served {
    /// Of this form: the compressed one has its own.
    etag: String,
    length: u64,
    gzip: Option<Bytes>,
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
            prepared: Arc::default(),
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

    /// The form of `file` to answer: compressed if `accepts_gzip` and it
    /// has that form. The file is read, hashed and compressed only the
    /// first time, and again when it changes.
    async fn served(&self, file: &Path, accepts_gzip: bool) -> io::Result<Served> {
        let metadata = tokio::fs::metadata(file).await?;
        let stamp = Stamp {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        };
        let known = self
            .prepared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(file)
            .filter(|prepared| prepared.stamp == stamp)
            .cloned();
        let prepared = match known {
            Some(prepared) => prepared,
            None => {
                let content = tokio::fs::read(file).await?;
                let compress = is_compressible(file);
                // Compressing the module takes a moment of a whole
                // processor: not on the threads that answer requests.
                let prepared =
                    tokio::task::spawn_blocking(move || Prepared::of(&content, stamp, compress))
                        .await
                        .map_err(io::Error::other)??;
                self.prepared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(file.to_owned(), prepared.clone());
                prepared
            }
        };
        let hash = &prepared.hash;
        Ok(match prepared.gzip.filter(|_| accepts_gzip) {
            Some(gzip) => Served {
                etag: format!("\"{hash}-gzip\""),
                length: u64::try_from(gzip.len()).unwrap_or(u64::MAX),
                gzip: Some(gzip),
            },
            None => Served {
                etag: format!("\"{hash}\""),
                length: stamp.size,
                gzip: None,
            },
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
    // `data:`: the arrow of the selects is an SVG inside the CSS. The API
    // answers the images attached to the issues (E4-6, D82).
    let mut images = vec!["'self'", "data:"];
    images.extend(api_origin);
    [
        "default-src 'none'".to_owned(),
        format!("script-src {}", scripts.join(" ")),
        "style-src 'self'".to_owned(),
        format!("img-src {}", images.join(" ")),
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

/// Whether compressing the file makes it smaller: texts and WebAssembly.
/// Fonts and images already are compressed.
fn is_compressible(file: &Path) -> bool {
    matches!(
        file.extension().and_then(|extension| extension.to_str()),
        Some("html" | "js" | "wasm" | "css" | "svg" | "json")
    )
}

/// Whether the client takes gzip: `Accept-Encoding` names it, or `*`,
/// without `q=0`. What it says of gzip itself counts over the `*`.
fn accepts_gzip(headers: &HeaderMap) -> bool {
    let mut any = false;
    for value in headers.get_all(header::ACCEPT_ENCODING) {
        for coding in value.to_str().unwrap_or_default().split(',') {
            let mut parts = coding.split(';').map(str::trim);
            let name = parts.next().unwrap_or_default();
            let refused = parts.any(|parameter| {
                parameter
                    .strip_prefix("q=")
                    .or_else(|| parameter.strip_prefix("Q="))
                    .and_then(|weight| weight.trim().parse::<f32>().ok())
                    .is_some_and(|weight| weight <= 0.0)
            });
            if name.eq_ignore_ascii_case("gzip") {
                return !refused;
            }
            any |= name == "*" && !refused;
        }
    }
    any
}

/// Whether the client already has the form with this `etag`: one of those
/// `If-None-Match` lists, weak or not, or `*`.
fn already_has(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|known| known == "*" || known.strip_prefix("W/").unwrap_or(known) == etag)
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
    let Ok(served) = interface
        .served(&file, accepts_gzip(request.headers()))
        .await
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let unchanged = already_has(request.headers(), &served.etag);
    let compressed = served.gzip.is_some();
    let body = if unchanged || request.method() == Method::HEAD {
        Body::empty()
    } else if let Some(gzip) = served.gzip {
        Body::from(gzip)
    } else {
        match tokio::fs::read(&file).await {
            Ok(content) => Body::from(content),
            Err(_) => return StatusCode::NOT_FOUND.into_response(),
        }
    };
    let head = request.method() == Method::HEAD;
    let mut response = Response::new(body);
    if unchanged {
        *response.status_mut() = StatusCode::NOT_MODIFIED;
    }
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(content_type(&file)),
    );
    // The files keep their names from one build to the next, so the
    // browser asks again each time; an unchanged file is not sent again.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    if let Ok(etag) = HeaderValue::from_str(&served.etag) {
        headers.insert(header::ETAG, etag);
    }
    // A cache in between keeps the two forms apart.
    if is_compressible(&file) {
        headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    if !unchanged {
        if compressed {
            headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        }
        // Without a body there is nothing to count it from. The body of a
        // `GET` says its own length.
        if head {
            headers.insert(header::CONTENT_LENGTH, HeaderValue::from(served.length));
        }
    }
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
    // Once a browser has reached Ceiba over HTTPS, keep it on HTTPS for a
    // year. Browsers ignore it over plain HTTP (local mode, localhost), so it
    // is safe to send always. Without `includeSubDomains`: a self-hoster may
    // run other services without HTTPS below Ceiba's domain.
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000"),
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

    async fn ask(router: &Router, method: Method, headers: &[(&str, &str)]) -> Response {
        let mut request = Request::builder().method(method).uri("/app.js");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    fn said(response: &Response, name: header::HeaderName) -> Option<&str> {
        response.headers().get(name).map(|v| v.to_str().unwrap())
    }

    async fn content(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec()
    }

    #[tokio::test]
    async fn an_unchanged_file_is_not_sent_again() {
        let (dir, router) = interface();
        std::fs::write(dir.path().join("app.js"), "one()").unwrap();
        let first = ask(&router, Method::GET, &[]).await;
        assert_eq!(first.status(), StatusCode::OK);
        let etag = said(&first, header::ETAG).unwrap().to_owned();
        assert_eq!(
            said(&first, header::STRICT_TRANSPORT_SECURITY),
            Some("max-age=31536000")
        );
        assert_eq!(content(first).await, b"one()");

        for known in [etag.clone(), format!("W/{etag}"), format!("\"x\", {etag}")] {
            let again = ask(&router, Method::GET, &[("if-none-match", &known)]).await;
            assert_eq!(again.status(), StatusCode::NOT_MODIFIED, "{known}");
            assert_eq!(said(&again, header::ETAG), Some(etag.as_str()));
            assert!(said(&again, header::CONTENT_SECURITY_POLICY).is_some());
            assert!(content(again).await.is_empty());
        }

        // A new build of the file is sent whole.
        std::fs::write(dir.path().join("app.js"), "two(2)").unwrap();
        let changed = ask(&router, Method::GET, &[("if-none-match", &etag)]).await;
        assert_eq!(changed.status(), StatusCode::OK);
        assert_ne!(said(&changed, header::ETAG), Some(etag.as_str()));
        assert_eq!(content(changed).await, b"two(2)");
    }

    #[tokio::test]
    async fn a_text_is_compressed_for_whoever_accepts_it() {
        let (dir, router) = interface();
        let text = "function repeated() {}\n".repeat(200);
        std::fs::write(dir.path().join("app.js"), &text).unwrap();

        let plain = ask(&router, Method::GET, &[]).await;
        assert_eq!(said(&plain, header::CONTENT_ENCODING), None);
        assert_eq!(said(&plain, header::VARY), Some("Accept-Encoding"));
        let plain_etag = said(&plain, header::ETAG).unwrap().to_owned();
        assert_eq!(content(plain).await, text.as_bytes());

        let accepts = ("accept-encoding", "gzip, deflate, br");
        let gzip = ask(&router, Method::GET, &[accepts]).await;
        assert_eq!(said(&gzip, header::CONTENT_ENCODING), Some("gzip"));
        let etag = said(&gzip, header::ETAG).unwrap().to_owned();
        assert_ne!(etag, plain_etag, "each form has its own");
        let sent = content(gzip).await;
        assert!(sent.len() < text.len());
        let mut read = String::new();
        io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&sent[..]), &mut read).unwrap();
        assert_eq!(read, text);

        let again = ask(&router, Method::GET, &[accepts, ("if-none-match", &etag)]).await;
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);

        // `HEAD` says the same without the body.
        let head = ask(&router, Method::HEAD, &[accepts]).await;
        assert_eq!(
            said(&head, header::CONTENT_LENGTH),
            Some(sent.len().to_string().as_str())
        );
        assert!(content(head).await.is_empty());
        let head = ask(&router, Method::HEAD, &[]).await;
        assert_eq!(
            said(&head, header::CONTENT_LENGTH),
            Some(text.len().to_string().as_str())
        );
    }

    #[test]
    fn gzip_goes_only_to_whoever_takes_it() {
        let takes = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::ACCEPT_ENCODING, value.parse().unwrap());
            accepts_gzip(&headers)
        };
        assert!(takes("gzip"));
        assert!(takes("br;q=1.0, GZIP;q=0.5"));
        assert!(takes("*"));
        assert!(!takes("br"));
        assert!(!takes("gzip;q=0"));
        assert!(!takes("*, gzip;q=0"));
        assert!(!takes("*;q=0"));
        assert!(!accepts_gzip(&HeaderMap::new()));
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
        assert!(
            content_security_policy(&[], Some("https://api.example.com"))
                .contains("img-src 'self' data: https://api.example.com;")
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
