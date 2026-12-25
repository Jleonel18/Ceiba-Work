//! The limits of the adapter (E1-11, D28). The per-account limit lives in
//! the `LogIn` use case; the adapter only answers it with `Retry-After`
//! (see `error_mapping::log_in_error`).
//!
//! - Per client address: [`count_client_request`] runs before every route
//!   that needs no session (found, register, log in, use a one-time code)
//!   and spends one request of the address's budget ([`ClientAddresses`]).
//! - Password checks at the same time: every handler that hashes or
//!   verifies a password holds a [`PasswordCheckPermit`] from
//!   [`PasswordChecks::acquire`] while its use case runs.
//!
//! Both are transport protection, kept in the memory of this process (D27):
//! they are not concepts of the domain.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Mutex, PoisonError};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderName, Method};
use axum::middleware::Next;
use axum::response::Response;
use ceiba_kernel::{BudgetAnswer, Clock, Id, WriteBudget};
use tokio::sync::{Semaphore, SemaphorePermit};

use crate::error::ApiError;
use crate::ports::IdentityPorts;
use crate::state::AppState;

/// How long the budget of an address lasts, from its first counted request.
const WINDOW_MILLIS: i64 = 60_000;

/// How many addresses are tracked at most. Without a cap, requests from
/// ever new addresses (an IPv6 block offers plenty) would grow the table
/// until the server runs out of memory: the limiter would itself be a way
/// to take the server down. Each entry takes a few dozen bytes.
pub(crate) const MAX_TRACKED_ADDRESSES: usize = 100_000;

/// The seconds `Retry-After` asks to wait from `now_millis` until
/// `until_millis`: rounded up, so a client that obeys is never refused
/// again for being a few milliseconds early, and at least one.
pub(crate) fn retry_after_seconds(now_millis: i64, until_millis: i64) -> u64 {
    // Negative (already past) becomes zero, then one.
    let millis = u64::try_from(until_millis.saturating_sub(now_millis)).unwrap_or(0);
    millis.div_ceil(1000).max(1)
}

// ---------------------------------------------------------------------------
// Per client address
// ---------------------------------------------------------------------------

/// Whom a budget belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ClientKey {
    V4(Ipv4Addr),
    /// The first 64 bits of an IPv6 address: one customer routinely owns a
    /// whole /64, so counting each address apart would hand them 2^64
    /// budgets.
    V6Prefix(u64),
    /// No address could be determined: all such requests share one budget,
    /// so a missing address never means no limit.
    Unknown,
}

impl ClientKey {
    fn of(address: IpAddr) -> Self {
        // An IPv4 address mapped into IPv6 (`::ffff:203.0.113.7`) is that
        // IPv4 address.
        match address.to_canonical() {
            IpAddr::V4(address) => Self::V4(address),
            IpAddr::V6(address) => {
                let prefix = u64::try_from(address.to_bits() >> 64).unwrap_or(u64::MAX);
                Self::V6Prefix(prefix)
            }
        }
    }
}

/// The last address of the header: the one the operator's proxy appended.
/// Anything before it was written by the client and is not trusted. Several
/// lines of the header count as one list, in order.
fn last_address_in(headers: &HeaderMap, name: &HeaderName) -> Option<IpAddr> {
    let line = headers.get_all(name).iter().next_back()?;
    let last = line.to_str().ok()?.rsplit(',').next()?.trim();
    last.parse::<IpAddr>()
        .ok()
        .or_else(|| last.parse::<SocketAddr>().ok().map(|socket| socket.ip()))
}

/// The budget of one address in its current window.
#[derive(Debug, Clone, Copy)]
struct Window {
    started_millis: i64,
    spent: u32,
}

impl Window {
    fn starting(now_millis: i64) -> Self {
        Self {
            started_millis: now_millis,
            spent: 0,
        }
    }

    fn ends_millis(self) -> i64 {
        self.started_millis.saturating_add(WINDOW_MILLIS)
    }

    /// Also ended if the clock went back by more than a window (a wall
    /// clock may be corrected): otherwise the address would wait for the
    /// clock to catch up.
    fn has_ended(self, now_millis: i64) -> bool {
        now_millis >= self.ends_millis()
            || now_millis < self.started_millis.saturating_sub(WINDOW_MILLIS)
    }

    fn retry_after(self, now_millis: i64) -> u64 {
        retry_after_seconds(now_millis, self.ends_millis()).min(60)
    }
}

#[derive(Debug, Default)]
struct Table {
    windows: HashMap<ClientKey, Window>,
    /// While the table is full: no window ends before this instant, so
    /// sweeping it before then would free nothing. It saves a sweep of the
    /// whole table on every request from a new address while it is full.
    /// No window can end earlier later on either: a window only restarts
    /// later, and a new one ends a whole window after it starts.
    nothing_ends_before: Option<i64>,
}

impl Table {
    /// Counts one request of `key` if its budget allows it; otherwise the
    /// seconds to wait.
    fn spend(
        &mut self,
        key: ClientKey,
        now_millis: i64,
        budget: u32,
        capacity: usize,
    ) -> Result<(), u64> {
        if !self.windows.contains_key(&key) {
            self.make_room(now_millis, capacity)?;
        }
        let window = self
            .windows
            .entry(key)
            .or_insert_with(|| Window::starting(now_millis));
        if window.has_ended(now_millis) {
            *window = Window::starting(now_millis);
        }
        if window.spent >= budget {
            return Err(window.retry_after(now_millis));
        }
        window.spent += 1;
        Ok(())
    }

    /// Room for one more address: if the table is full, the windows that
    /// ended are dropped; if it is still full, the new address waits until
    /// the first window ends. The addresses already tracked keep working.
    fn make_room(&mut self, now_millis: i64, capacity: usize) -> Result<(), u64> {
        if self.windows.len() < capacity {
            return Ok(());
        }
        let worth_sweeping = self.nothing_ends_before.is_none_or(|until| {
            now_millis >= until || now_millis < until.saturating_sub(2 * WINDOW_MILLIS)
        });
        if worth_sweeping {
            self.windows
                .retain(|_, window| !window.has_ended(now_millis));
            self.nothing_ends_before = self.windows.values().map(|w| w.ends_millis()).min();
        }
        if self.windows.len() < capacity {
            return Ok(());
        }
        let until = self
            .nothing_ends_before
            .unwrap_or(now_millis.saturating_add(WINDOW_MILLIS));
        Err(retry_after_seconds(now_millis, until).min(60))
    }
}

/// The budgets of the client addresses on the routes without session: a
/// fixed window per address, which starts with its first counted request
/// and lasts a minute on the server's clock.
#[derive(Debug)]
pub(crate) struct ClientAddresses {
    budget: u32,
    capacity: usize,
    /// `None` also when the configured name is not a valid header name:
    /// then the connection's address is used. The composition root
    /// validates it before starting.
    header: Option<HeaderName>,
    /// Checking and counting happen under this one lock, with no `.await`
    /// inside, so requests at the same time can never all see room left.
    table: Mutex<Table>,
}

impl ClientAddresses {
    pub(crate) fn new(budget: u32, header: Option<&str>) -> Self {
        Self::with_capacity(budget, header, MAX_TRACKED_ADDRESSES)
    }

    fn with_capacity(budget: u32, header: Option<&str>, capacity: usize) -> Self {
        Self {
            budget,
            capacity,
            header: header.and_then(|name| HeaderName::try_from(name).ok()),
            table: Mutex::new(Table::default()),
        }
    }

    /// Whom the request is counted against: the configured header if it
    /// names an address, else the connection, else the shared unknown
    /// bucket.
    fn key_of(&self, request: &Request) -> ClientKey {
        self.address_of(request)
            .map_or(ClientKey::Unknown, ClientKey::of)
    }

    /// The client's address: the configured header if it names one, else
    /// the connection's. The logs of the security events write it (D64).
    pub(crate) fn address_of(&self, request: &Request) -> Option<IpAddr> {
        let from_header = self
            .header
            .as_ref()
            .and_then(|name| last_address_in(request.headers(), name));
        let from_connection = || {
            request
                .extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|ConnectInfo(socket)| socket.ip())
        };
        from_header.or_else(from_connection)
    }

    /// Spends one request of `key`'s budget, or refuses it with 429
    /// `too_many_requests` and the seconds until its window ends.
    ///
    /// The clock is read inside the critical section, so the instants the
    /// table sees never go back between two requests. A poisoned lock is
    /// recovered rather than turned into a 500: nothing inside can panic
    /// half way through an update, and at worst a counter is off by one,
    /// which is better than refusing every login of the server.
    fn spend(&self, key: ClientKey, clock: &impl Clock) -> Result<(), ApiError> {
        let mut table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        let now_millis = clock.now().as_unix_millis();
        table
            .spend(key, now_millis, self.budget, self.capacity)
            .map_err(ApiError::too_many_requests)
    }
}

/// Middleware of the routes without session: counts the request against its
/// client address before anything else is done for it (its body is not even
/// read), whatever its outcome will be.
pub(crate) async fn count_client_request<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let key = state.client_addresses.key_of(&request);
    state.client_addresses.spend(key, state.ports.clock())?;
    Ok(next.run(request).await)
}

// ---------------------------------------------------------------------------
// Writes per account
// ---------------------------------------------------------------------------

/// Whether the method writes: only those spend the budget of writes (D51).
pub(crate) fn is_write(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// Spends one write of `account`'s budget, kept in the database through the
/// [`WriteBudget`] port so every instance of the server counts against the
/// same one (D51). Over the budget it is 429 `too_many_requests` with the
/// seconds until the window ends; a storage failure is a 500.
pub(crate) async fn spend_write<P: IdentityPorts>(
    state: &AppState<P>,
    account: Id,
) -> Result<(), ApiError> {
    let answer = state
        .ports
        .write_budget()
        .spend(
            account,
            state.ports.clock().now(),
            state.config.writes_per_minute_per_account,
            WINDOW_MILLIS,
        )
        .await
        .map_err(|error| ApiError::internal(error.message))?;
    match answer {
        BudgetAnswer::Spent => Ok(()),
        BudgetAnswer::Exhausted { retry_after_millis } => Err(ApiError::too_many_requests(
            retry_after_seconds(0, retry_after_millis).min(60),
        )),
    }
}

/// How many issues one write of the account's budget pays for (D51, D88).
const ISSUES_PER_WRITE: usize = 10;

/// Spends the writes of a request that writes `issues` issues, except the
/// one [`crate::session::Actor`] already spent.
pub(crate) async fn spend_writes_of<P: IdentityPorts>(
    state: &AppState<P>,
    account: Id,
    issues: usize,
) -> Result<(), ApiError> {
    for _ in 1..issues.div_ceil(ISSUES_PER_WRITE) {
        spend_write(state, account).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Password checks at the same time
// ---------------------------------------------------------------------------

/// How many password checks may run at the same time (D28).
#[derive(Debug)]
pub(crate) struct PasswordChecks {
    places: Semaphore,
}

/// Held while a use case hashes or verifies a password; dropping it frees
/// the place.
#[must_use = "the place is freed as soon as the permit is dropped"]
pub(crate) struct PasswordCheckPermit<'a> {
    _place: SemaphorePermit<'a>,
}

impl PasswordChecks {
    /// `places` is taken as at least one: zero would refuse every login.
    pub(crate) fn new(places: usize) -> Self {
        Self {
            places: Semaphore::new(places.clamp(1, Semaphore::MAX_PERMITS)),
        }
    }

    /// A place to check a password, if one is free right now. It never
    /// waits for one: a queue would hold the requests (and their memory)
    /// that the cap is there to refuse, so a full server answers 503
    /// `server_busy` with `Retry-After: 1` at once.
    pub(crate) fn acquire(&self) -> Result<PasswordCheckPermit<'_>, ApiError> {
        // The semaphore is never closed: any error means no place is free.
        self.places
            .try_acquire()
            .map(|place| PasswordCheckPermit { _place: place })
            .map_err(|_| ApiError::server_busy())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::sync::{Arc, Barrier};

    use axum::body::Body;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use ceiba_kernel::Timestamp;

    use super::*;

    struct At(Timestamp);

    impl Clock for At {
        fn now(&self) -> Timestamp {
            self.0
        }
    }

    fn at(seconds: i64) -> At {
        At(Timestamp::from_unix_millis(1_800_000_000_000 + seconds * 1000).unwrap())
    }

    fn key(address: &str) -> ClientKey {
        ClientKey::of(address.parse().unwrap())
    }

    /// The status and `Retry-After` of a refusal.
    fn refusal(result: Result<(), ApiError>) -> (StatusCode, String) {
        let response = result.expect_err("refused").into_response();
        let retry_after = response.headers()["retry-after"].to_str().unwrap();
        (response.status(), retry_after.to_owned())
    }

    #[test]
    fn retry_after_rounds_up_and_is_at_least_one_second() {
        assert_eq!(retry_after_seconds(0, 45_000), 45);
        assert_eq!(retry_after_seconds(0, 44_001), 45);
        assert_eq!(retry_after_seconds(0, 1), 1);
        assert_eq!(retry_after_seconds(0, 0), 1);
        assert_eq!(retry_after_seconds(10, 0), 1);
    }

    #[test]
    fn the_budget_lasts_a_fixed_window_from_the_first_request() {
        let limiter = ClientAddresses::new(20, None);
        let ana = key("203.0.113.7");
        for _ in 0..20 {
            limiter.spend(ana, &at(0)).unwrap();
        }
        assert_eq!(
            refusal(limiter.spend(ana, &at(15))),
            (StatusCode::TOO_MANY_REQUESTS, "45".to_owned())
        );
        // Refusals do not stretch the window.
        assert_eq!(refusal(limiter.spend(ana, &at(59))).1, "1");
        limiter.spend(ana, &at(60)).unwrap();
        // Another address has its own budget.
        limiter.spend(key("198.51.100.9"), &at(15)).unwrap();
    }

    #[test]
    fn a_window_that_the_clock_left_far_behind_starts_again() {
        let limiter = ClientAddresses::new(1, None);
        let ana = key("203.0.113.7");
        limiter.spend(ana, &at(1000)).unwrap();
        assert_eq!(refusal(limiter.spend(ana, &at(990))).1, "60");
        limiter.spend(ana, &at(900)).unwrap();
    }

    #[test]
    fn a_zero_budget_refuses_everything() {
        let limiter = ClientAddresses::new(0, None);
        assert_eq!(refusal(limiter.spend(key("203.0.113.7"), &at(0))).1, "60");
    }

    #[test]
    fn requests_at_the_same_time_never_overspend_the_budget() {
        let limiter = Arc::new(ClientAddresses::new(20, None));
        let start = Arc::new(Barrier::new(21));
        let threads: Vec<_> = (0..21)
            .map(|_| {
                let limiter = Arc::clone(&limiter);
                let start = Arc::clone(&start);
                std::thread::spawn(move || {
                    start.wait();
                    limiter.spend(key("203.0.113.7"), &at(0)).is_ok()
                })
            })
            .collect();
        let passed = threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .filter(|passed| *passed)
            .count();
        assert_eq!(passed, 20);
    }

    #[test]
    fn ipv6_addresses_share_the_budget_of_their_64_prefix() {
        assert_eq!(key("2001:db8:1:2::1"), key("2001:db8:1:2:ffff::9"));
        assert_ne!(key("2001:db8:1:2::1"), key("2001:db8:1:3::1"));
        assert_eq!(key("::ffff:203.0.113.7"), key("203.0.113.7"));
        assert_ne!(key("203.0.113.7"), key("203.0.113.8"));

        let limiter = ClientAddresses::new(1, None);
        limiter.spend(key("2001:db8:1:2::1"), &at(0)).unwrap();
        assert!(limiter.spend(key("2001:db8:1:2::2"), &at(0)).is_err());
    }

    #[test]
    fn a_full_table_drops_ended_windows_before_refusing_a_new_address() {
        let limiter = ClientAddresses::with_capacity(5, None, 2);
        limiter.spend(key("192.0.2.1"), &at(0)).unwrap();
        limiter.spend(key("192.0.2.2"), &at(30)).unwrap();
        // Full, and no window has ended: a new address waits for the first
        // one to end; the tracked ones keep working.
        assert_eq!(refusal(limiter.spend(key("192.0.2.3"), &at(40))).1, "20");
        limiter.spend(key("192.0.2.1"), &at(40)).unwrap();
        limiter.spend(key("192.0.2.2"), &at(40)).unwrap();
        // The first window ended: its place goes to the new address.
        limiter.spend(key("192.0.2.3"), &at(60)).unwrap();
        assert_eq!(limiter.table.lock().unwrap().windows.len(), 2);
        assert!(
            !limiter
                .table
                .lock()
                .unwrap()
                .windows
                .contains_key(&key("192.0.2.1"))
        );
    }

    fn request(header: Option<(&str, &str)>, connection: Option<&str>) -> Request {
        let mut builder = Request::builder();
        if let Some((name, value)) = header {
            builder = builder.header(name, value);
        }
        if let Some(connection) = connection {
            let socket = SocketAddr::new(connection.parse().unwrap(), 4000);
            builder = builder.extension(ConnectInfo(socket));
        }
        builder.body(Body::empty()).unwrap()
    }

    #[test]
    fn the_address_comes_from_the_connection_unless_a_header_is_configured() {
        let forwarded = Some(("x-forwarded-for", "1.1.1.1, 203.0.113.7"));
        let direct = ClientAddresses::new(20, None);
        assert_eq!(
            direct.key_of(&request(forwarded, Some("10.0.0.1"))),
            key("10.0.0.1")
        );
        assert_eq!(direct.key_of(&request(None, None)), ClientKey::Unknown);

        let proxied = ClientAddresses::new(20, Some("X-Forwarded-For"));
        assert_eq!(
            proxied.key_of(&request(forwarded, Some("10.0.0.1"))),
            key("203.0.113.7")
        );
        // Missing or unreadable: the connection.
        assert_eq!(
            proxied.key_of(&request(None, Some("10.0.0.1"))),
            key("10.0.0.1")
        );
        let garbage = Some(("x-forwarded-for", "203.0.113.7, not-an-address"));
        assert_eq!(
            proxied.key_of(&request(garbage, Some("10.0.0.1"))),
            key("10.0.0.1")
        );
        assert_eq!(proxied.key_of(&request(garbage, None)), ClientKey::Unknown);
    }

    #[test]
    fn the_last_line_and_last_value_of_the_header_is_the_proxys() {
        let mut headers = HeaderMap::new();
        let name = HeaderName::from_static("x-forwarded-for");
        headers.append(&name, "6.6.6.6".parse().unwrap());
        headers.append(&name, "1.1.1.1, [2001:db8::1]:443".parse().unwrap());
        assert_eq!(
            last_address_in(&headers, &name),
            Some("2001:db8::1".parse().unwrap())
        );
    }

    #[test]
    fn password_checks_never_queue_past_the_cap() {
        let checks = PasswordChecks::new(2);
        let first = checks.acquire().unwrap();
        let _second = checks.acquire().unwrap();
        let busy = checks.acquire().err().unwrap().into_response();
        assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(busy.headers()["retry-after"], "1");
        drop(first);
        let _third = checks.acquire().unwrap();
    }

    #[test]
    fn zero_places_is_taken_as_one() {
        let checks = PasswordChecks::new(0);
        let _only = checks.acquire().unwrap();
        assert!(checks.acquire().is_err());
    }
}
