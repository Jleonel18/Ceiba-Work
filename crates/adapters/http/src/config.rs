use std::fmt;
use std::sync::Arc;

use ceiba_identity::domain::{LoginThrottlePolicy, SessionPolicy};

/// Receives the detail of every internal error (a 500): the response only
/// says `internal_error`, so this is the only place the detail goes. The
/// server prints it to its error output until logging exists (E19).
pub type InternalErrorHook = Arc<dyn Fn(&str) + Send + Sync>;

/// What the composition root decides about the adapter.
#[derive(Clone)]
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
    pub on_internal_error: InternalErrorHook,
    /// Local mode, for the desktop (E13-1, D63). The adapter reads no
    /// cookie: every request acts as the workspace's local account, and
    /// answers as without a session while the workspace is not open. It
    /// adds `POST /workspace`, which opens it, and the routes that make no
    /// sense with a single person (founding, signing up, sessions,
    /// passwords, team code, expelling, project codes and members) answer
    /// 404. The limits of the routes without session do not apply: they
    /// do not exist here.
    pub local_mode: bool,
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
            // The adapter never prints: whoever runs it decides where the
            // detail goes.
            on_internal_error: Arc::new(|_| {}),
            local_mode: false,
        }
    }
}

impl fmt::Debug for HttpConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpConfig")
            .field("secure_cookies", &self.secure_cookies)
            .field("allowed_origins", &self.allowed_origins)
            .field("session_policy", &self.session_policy)
            .field("login_throttle", &self.login_throttle)
            .field(
                "requests_per_minute_without_session",
                &self.requests_per_minute_without_session,
            )
            .field(
                "writes_per_minute_per_account",
                &self.writes_per_minute_per_account,
            )
            .field("client_address_header", &self.client_address_header)
            .field("max_password_checks", &self.max_password_checks)
            .field("local_mode", &self.local_mode)
            .finish_non_exhaustive()
    }
}
