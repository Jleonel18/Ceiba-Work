//! Keeping a file attached to an issue (E4-6, D82) or exported from a
//! project (E8-5, D89). A browser would save
//! what the server says is to be downloaded; the window has no downloads of
//! its own, so the desktop asks the local API for the file and the person
//! chooses where it goes.

use axum::Router;
use http::header::CONTENT_DISPOSITION;
use http::{Request, StatusCode};
use percent_encoding::percent_decode_str;

use crate::bridge;

/// A file read from the local API, still to be saved.
#[derive(Debug, PartialEq, Eq)]
pub struct Download {
    /// The name to suggest, which any system accepts.
    pub name: String,
    pub content: Vec<u8>,
}

/// Asks the router for the file at `url`, an address of the window's own
/// origin, or says with which status it was refused.
pub async fn fetch(router: Router, url: &str) -> Result<Download, StatusCode> {
    let request = Request::get(url)
        .body(Vec::new())
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let response = bridge::handle(router, request).await;
    if response.status() != StatusCode::OK {
        return Err(response.status());
    }
    let name = response
        .headers()
        .get(CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .and_then(file_name)
        .unwrap_or_default();
    Ok(Download {
        name: accepted_name(&name),
        content: response.into_body(),
    })
}

/// The name of `filename*=UTF-8''…` (RFC 8187), the way the API writes it.
fn file_name(disposition: &str) -> Option<String> {
    let (_, encoded) = disposition.split_once("filename*=UTF-8''")?;
    let name = percent_decode_str(encoded).decode_utf8().ok()?;
    Some(name.into_owned())
}

/// The name without what some system refuses in one: Windows takes none of
/// these characters, nor a dot or a space at the end.
fn accepted_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            other if other.is_control() => '_',
            other => other,
        })
        .collect();
    let name = name.trim_end_matches(['.', ' ']);
    if name.is_empty() { "archivo" } else { name }.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_the_one_the_api_wrote() {
        assert_eq!(
            file_name("attachment; filename*=UTF-8''a%C3%B1o%201%27.txt").as_deref(),
            Some("año 1'.txt")
        );
        assert_eq!(file_name("attachment"), None);
        assert_eq!(file_name("attachment; filename*=UTF-8''%FF"), None);
    }

    #[test]
    fn a_name_is_one_that_any_system_accepts() {
        assert_eq!(accepted_name("informe.pdf"), "informe.pdf");
        assert_eq!(accepted_name("10:30 ¿a*b?.txt"), "10_30 ¿a_b_.txt");
        assert_eq!(accepted_name("../a"), ".._a");
        for nothing in ["", "..", " . "] {
            assert_eq!(accepted_name(nothing), "archivo", "{nothing:?}");
        }
    }
}
