use std::fmt;

use ceiba_identity::application::DEFAULT_MAX_OWNED_ORGANIZATIONS;
use ceiba_identity::domain::{LoginThrottlePolicy, SessionPolicy};

/// The fewest characters an operator's metrics bearer token may contain.
pub const MIN_METRICS_TOKEN_LENGTH: usize = 32;

/// How much the files of an organization weigh at most unless told
/// otherwise: 1 GiB (D82).
pub const DEFAULT_ATTACHMENT_BYTES_PER_ORGANIZATION: u64 = 1024 * 1024 * 1024;

/// The bearer token that authorizes reading server metrics (D65).
#[derive(Clone, PartialEq, Eq)]
pub struct MetricsToken(String);

impl MetricsToken {
    /// Builds a token from visible ASCII without spaces and at least 32
    /// characters long.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidMetricsToken> {
        let value = value.into();
        if value.chars().count() < MIN_METRICS_TOKEN_LENGTH
            || !value
                .chars()
                .all(|character| ('!'..='~').contains(&character))
        {
            return Err(InvalidMetricsToken);
        }
        Ok(Self(value))
    }

    pub(crate) fn matches(&self, presented: &[u8]) -> bool {
        let expected = self.0.as_bytes();
        if expected.len() != presented.len() {
            return false;
        }
        // An early return could let a timing attack guess the token byte by byte.
        expected
            .iter()
            .zip(presented)
            .fold(0, |difference, (expected, presented)| {
                difference | (expected ^ presented)
            })
            == 0
    }
}

impl fmt::Debug for MetricsToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("MetricsToken(<hidden>)")
    }
}

/// The configured metrics token is too short or contains a non-visible
/// character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidMetricsToken;

impl fmt::Display for InvalidMetricsToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "metrics token must contain at least 32 visible ASCII characters, without spaces",
        )
    }
}

impl std::error::Error for InvalidMetricsToken {}

/// What the composition root decides about the adapter. Where the logs go
/// is not here: the adapter emits them with `tracing`, and the composition
/// root installs the subscriber (D64).
#[derive(Debug, Clone)]
pub struct HttpConfig {
    /// Marks the session cookie `Secure`, so browsers only send it over
    /// HTTPS. Turned off only to develop without HTTPS
    /// (`CEIBA_INSECURE_COOKIES=1`, D27).
    pub secure_cookies: bool,
    /// Origins, besides the server's own, whose pages may send writes
    /// (`https://ui.example:8080`), such as a user interface served from
    /// another address during development (`CEIBA_ALLOWED_ORIGINS`).
    pub allowed_origins: Vec<String>,
    pub session_policy: SessionPolicy,
    pub login_throttle: LoginThrottlePolicy,
    /// How many requests each client address may send per minute to the
    /// routes that need no session (found, register, log in, use a one-time
    /// code), all of them together (E1-11, D28). Zero refuses them all.
    pub requests_per_minute_without_session: u32,
    /// How many writes (`POST`, `PUT`, `PATCH`, `DELETE`) each account may
    /// send per minute to the routes with session, all of them together
    /// (D51). Reads do not count. Zero refuses every write.
    pub writes_per_minute_per_account: u32,
    /// The header that carries the client address, set by the operator's own
    /// reverse proxy (`X-Forwarded-For`, `CEIBA_CLIENT_IP_HEADER`). The last
    /// address in it is used: the one that proxy appended. Without it, or
    /// when the header is missing or unreadable, the address of the
    /// connection is used.
    ///
    /// Set it only when the server really sits behind that proxy and cannot
    /// be reached around it: otherwise anyone can write the header and
    /// spend another address's budget, or escape their own.
    pub client_address_header: Option<String>,
    /// How many passwords may be hashed or verified at the same time
    /// (`CEIBA_MAX_PASSWORD_CHECKS`, D28). Argon2id spends memory and
    /// processor on purpose; past this many, a request that needs a check is
    /// answered 503 `server_busy` instead of queued. By default, one per
    /// core; zero is taken as one.
    pub max_password_checks: usize,
    /// How many bytes the files attached to the issues of an organization
    /// may weigh together (`CEIBA_ATTACHMENTS_MAX_MIB`, D82). `None` for no
    /// limit, as on the desktop, whose disk is of whoever uses it.
    pub attachment_bytes_per_organization: Option<u64>,
    /// How many organizations a person may own to found one more
    /// (`CEIBA_MAX_OWNED_ORGANIZATIONS`, D107). With zero nobody founds
    /// any besides the first one of the server, and the interface does not
    /// offer it.
    pub max_owned_organizations: u32,
    /// Local mode, for the desktop (E13-1, D63). The adapter reads no
    /// cookie: every request acts as the workspace's local account, and
    /// answers as without a session while the workspace is not open. It
    /// adds `POST /workspace`, which opens it, and the routes that make no
    /// sense with a single person (founding, signing up, sessions,
    /// passwords, team code, expelling, project codes and members) answer
    /// 404. The limits of the routes without session do not apply: they
    /// do not exist here.
    pub local_mode: bool,
    /// `CEIBA_METRICS_TOKEN`; `None` means the route does not exist. The
    /// route is never registered in local mode (D65).
    pub metrics_token: Option<MetricsToken>,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            secure_cookies: true,
            allowed_origins: Vec::new(),
            session_policy: SessionPolicy::default(),
            login_throttle: LoginThrottlePolicy::default(),
            requests_per_minute_without_session: 20,
            writes_per_minute_per_account: 120,
            client_address_header: None,
            max_password_checks: std::thread::available_parallelism()
                .map(std::num::NonZeroUsize::get)
                .unwrap_or(1),
            attachment_bytes_per_organization: Some(DEFAULT_ATTACHMENT_BYTES_PER_ORGANIZATION),
            max_owned_organizations: DEFAULT_MAX_OWNED_ORGANIZATIONS,
            local_mode: false,
            metrics_token: None,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{InvalidMetricsToken, MIN_METRICS_TOKEN_LENGTH, MetricsToken};

    #[test]
    fn metrics_tokens_require_at_least_32_visible_ascii_characters_without_spaces() {
        assert_eq!(MIN_METRICS_TOKEN_LENGTH, 32);
        assert!(MetricsToken::new("a".repeat(31)).is_err());
        assert!(MetricsToken::new("a".repeat(32)).is_ok());
        for invalid in [
            format!("{} ", "a".repeat(31)),
            format!("{}\t", "a".repeat(31)),
            format!("{}ñ", "a".repeat(31)),
        ] {
            assert_eq!(MetricsToken::new(invalid), Err(InvalidMetricsToken));
        }
    }

    #[test]
    fn metrics_token_errors_and_debug_never_show_the_value() {
        let secret = "secret-metrics-token-01234567890";
        let invalid = &secret[..31];
        let error = MetricsToken::new(invalid.to_owned()).unwrap_err();
        assert!(!error.to_string().contains(invalid));
        let token = MetricsToken::new(secret).unwrap();
        assert!(!format!("{token:?}").contains(secret));
        assert_eq!(format!("{token:?}"), "MetricsToken(<hidden>)");
    }

    #[test]
    fn metrics_token_matches_only_the_exact_bytes() {
        let token = MetricsToken::new("metricas-de-prueba-0123456789abcdef").unwrap();
        let exact = b"metricas-de-prueba-0123456789abcdef";
        assert!(token.matches(exact));
        assert!(!token.matches(&exact[..exact.len() - 1]));
        let mut extra = exact.to_vec();
        extra.push(b'x');
        assert!(!token.matches(&extra));
        let mut different = exact.to_vec();
        different[10] ^= 1;
        assert!(!token.matches(&different));
    }
}
