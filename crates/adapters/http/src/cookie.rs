//! The session cookie (D27), read and written by hand: the format is small
//! and a cookie crate would add weight for nothing.

use axum::http::HeaderMap;
use axum::http::header::COOKIE;

/// Name of the cookie that carries the session token.
pub(crate) const SESSION_COOKIE: &str = "ceiba_session";

/// The session token the request presents, if any. The `Cookie` header may
/// carry several cookies, and a request may bring several `Cookie` headers;
/// the first `ceiba_session` with a value wins. An empty value is no
/// session: it is what a deleted cookie leaves.
pub(crate) fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == SESSION_COOKIE && !value.is_empty())
        .map(|(_, value)| value)
}

/// Whether `value` can travel as a cookie value as it is (RFC 6265
/// `cookie-octet`): printable ASCII except spaces, double quotes, commas,
/// semicolons and backslashes. Session tokens are hexadecimal, so they
/// always can; this guards the round trip if that ever changes.
pub(crate) fn is_cookie_value(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(
            |byte| matches!(byte, 0x21 | 0x23..=0x2B | 0x2D..=0x3A | 0x3C..=0x5B | 0x5D..=0x7E),
        )
}

/// `Set-Cookie` value that hands the session to the browser. `HttpOnly`
/// keeps it from the page's scripts, `SameSite=Strict` keeps other sites'
/// pages from sending it, and it lasts as long as the session.
pub(crate) fn session_cookie(token: &str, max_age_seconds: u64, secure: bool) -> String {
    format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly;{} SameSite=Strict; Max-Age={max_age_seconds}",
        secure_attribute(secure)
    )
}

/// `Set-Cookie` value that tells the browser to forget the session: the
/// same attributes, an empty value and no time left.
pub(crate) fn deleted_session_cookie(secure: bool) -> String {
    session_cookie("", 0, secure)
}

fn secure_attribute(secure: bool) -> &'static str {
    if secure { " Secure;" } else { "" }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::http::HeaderValue;

    use super::*;

    fn headers(cookies: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for cookie in cookies {
            headers.append(COOKIE, HeaderValue::from_str(cookie).unwrap());
        }
        headers
    }

    #[test]
    fn finds_the_session_among_other_cookies() {
        let headers = headers(&["theme=dark; ceiba_session=abc123;lang=es"]);
        assert_eq!(session_token(&headers), Some("abc123"));
    }

    #[test]
    fn finds_the_session_in_any_cookie_header() {
        let headers = headers(&["theme=dark", "ceiba_session=abc123"]);
        assert_eq!(session_token(&headers), Some("abc123"));
    }

    #[test]
    fn no_cookie_or_an_empty_one_is_no_session() {
        assert_eq!(session_token(&headers(&[])), None);
        assert_eq!(session_token(&headers(&["ceiba_session="])), None);
        assert_eq!(session_token(&headers(&["other_session=abc"])), None);
        assert_eq!(session_token(&headers(&["xceiba_session=abc"])), None);
    }

    #[test]
    fn writes_every_attribute() {
        assert_eq!(
            session_cookie("abc123", 2_592_000, true),
            "ceiba_session=abc123; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=2592000"
        );
        assert_eq!(
            session_cookie("abc123", 60, false),
            "ceiba_session=abc123; Path=/; HttpOnly; SameSite=Strict; Max-Age=60"
        );
    }

    #[test]
    fn deleting_keeps_the_attributes_with_no_value_and_no_time() {
        assert_eq!(
            deleted_session_cookie(true),
            "ceiba_session=; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=0"
        );
    }

    #[test]
    fn a_hexadecimal_token_round_trips() {
        let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert!(is_cookie_value(token));
        let written = session_cookie(token, 60, true);
        let (pair, _) = written.split_once(';').unwrap();
        assert_eq!(session_token(&headers(&[pair])), Some(token));
    }

    #[test]
    fn rejects_values_a_cookie_cannot_carry() {
        for value in ["", "a b", "a;b", "a,b", "a\"b", "a\\b", "ñ"] {
            assert!(!is_cookie_value(value), "{value:?}");
        }
        assert!(is_cookie_value("token-1"));
    }
}
