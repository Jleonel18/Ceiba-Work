use ceiba_identity::domain::{LoginThrottlePolicy, SessionPolicy};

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
            local_mode: false,
        }
    }
}
