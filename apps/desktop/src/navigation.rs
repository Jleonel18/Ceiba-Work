//! Where the desktop window may go. The window only shows the interface,
//! served by the desktop's own protocol; a link to anything else, such as a
//! link in a comment (E4-4), opens in the system's browser, so the window
//! never leaves the interface and no outside page runs next to the `ceiba`
//! protocol.

use ceiba_http::API_PREFIX;
use tauri::Url;

use crate::DESKTOP_ORIGIN;

/// What the window does with a navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    /// A page of the interface: the window goes there.
    Stay,
    /// A file attached to an issue (E4-6, D82) or exported from a project
    /// (E8-5, D89): the person chooses where to keep it, and the window stays
    /// where it is.
    Download,
    /// A web or mail address: the system's browser or mail app opens it,
    /// and the window stays where it is.
    OpenOutside,
    /// Anything else (`file:`, `data:`, `javascript:`…): nothing happens.
    Refuse,
}

/// Decides what the window does with a navigation to `url`.
pub fn navigation(url: &Url) -> Navigation {
    if is_desktop_origin(url) {
        // An answer of the API is never a page of the interface.
        return match url.path().strip_prefix(API_PREFIX) {
            Some(rest) if rest.contains("/attachments/") && url.query() == Some("download=1") => {
                Navigation::Download
            }
            Some(rest) if is_export(rest) => Navigation::Download,
            Some(_) => Navigation::Refuse,
            None => Navigation::Stay,
        };
    }
    match url.scheme() {
        "http" | "https" | "mailto" => Navigation::OpenOutside,
        _ => Navigation::Refuse,
    }
}

/// Whether `path` is `/organizations/{org}/projects/{project}/export`.
fn is_export(path: &str) -> bool {
    let parts: Vec<_> = path.split('/').collect();
    matches!(
        parts.as_slice(),
        ["", "organizations", _, "projects", _, "export"]
    )
}

/// Whether `url` belongs to the window's own origin. The origin of a custom
/// scheme is opaque for the `url` crate, so it is compared by its parts.
fn is_desktop_origin(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && format!("{}://{host}", url.scheme()) == DESKTOP_ORIGIN
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn decide(url: &str) -> Navigation {
        navigation(&Url::parse(url).unwrap())
    }

    #[test]
    fn the_pages_of_the_interface_stay_in_the_window() {
        assert_eq!(decide(&format!("{DESKTOP_ORIGIN}/")), Navigation::Stay);
        assert_eq!(
            decide(&format!("{DESKTOP_ORIGIN}/projects/0190?tab=board")),
            Navigation::Stay
        );
    }

    #[test]
    fn an_attached_file_is_kept_and_no_other_answer_of_the_api_replaces_the_window() {
        let file = format!("{DESKTOP_ORIGIN}/api/v1/organizations/a/projects/b/issues/c");
        assert_eq!(
            decide(&format!("{file}/attachments/d?download=1")),
            Navigation::Download
        );
        for other in ["/attachments/d", "/attachments", "?download=1", ""] {
            assert_eq!(
                decide(&format!("{file}{other}")),
                Navigation::Refuse,
                "{other}"
            );
        }
    }

    #[test]
    fn an_exported_file_is_kept() {
        let project = format!("{DESKTOP_ORIGIN}/api/v1/organizations/a/projects/b");
        assert_eq!(
            decide(&format!("{project}/export?q=&language=es&separator=comma")),
            Navigation::Download
        );
        for other in ["/search?q=/export", "/import?apply=true", "/issues/export"] {
            assert_eq!(
                decide(&format!("{project}{other}")),
                Navigation::Refuse,
                "{other}"
            );
        }
    }

    #[test]
    fn web_and_mail_addresses_open_outside() {
        assert_eq!(decide("https://example.com/a"), Navigation::OpenOutside);
        assert_eq!(decide("http://example.com"), Navigation::OpenOutside);
        assert_eq!(decide("mailto:ana@example.com"), Navigation::OpenOutside);
    }

    #[test]
    fn look_alikes_of_the_desktop_origin_do_not_stay() {
        assert_ne!(decide("ceiba://localhost.example.com/"), Navigation::Stay);
        assert_ne!(decide("ceiba://evil@localhost/"), Navigation::Stay);
        assert_ne!(decide("ceiba://localhost:8080/"), Navigation::Stay);
        assert_ne!(
            decide("http://ceiba.localhost.example.com/"),
            Navigation::Stay
        );
        assert_ne!(decide("http://ceiba.localhost:8080/"), Navigation::Stay);
    }

    #[test]
    fn other_schemes_are_refused() {
        assert_eq!(decide("file:///etc/passwd"), Navigation::Refuse);
        assert_eq!(decide("javascript:alert(1)"), Navigation::Refuse);
        assert_eq!(decide("data:text/html,hi"), Navigation::Refuse);
    }
}
