//! How the providers are reached: over `ureq`, the HTTP client Ceiba already
//! has, with the same few places for all of them.

use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use anthropic::transport::{AttemptOptions, Body, HttpClient, TransportError, http};
use ceiba_ai::domain::ApiKey;
use tokio::sync::Semaphore;
use ureq::Agent;

/// The biggest answer that is read: the longest a model gives is far
/// shorter.
const MAX_ANSWER_BYTES: u64 = 10 * 1024 * 1024;

/// How long one question may take, whatever happens. `ureq` stops then by
/// itself: a thread that waits cannot be stopped from outside.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(180);

/// How many questions wait for their answer at once: each one takes a thread
/// of those that also check passwords and read the interface.
const MAX_AT_ONCE: usize = 32;

/// How many of them may be of one key, which is of one organization: it
/// cannot leave the others without a place.
const MAX_OF_A_KEY: usize = 8;

#[derive(Debug, Clone)]
pub(crate) struct Transport {
    agent: Agent,
    places: Arc<Semaphore>,
    /// The places of each key in use, by its hash: no key is kept.
    shares: Arc<Mutex<BTreeMap<u64, Weak<Semaphore>>>>,
    hasher: RandomState,
}

/// The transport, for the questions of one key.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    agent: Agent,
    places: Arc<Semaphore>,
    share: Arc<Semaphore>,
}

impl Transport {
    pub(crate) fn new() -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .timeout_connect(Some(Duration::from_secs(10)))
            // The key goes to that address and to no other.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            agent,
            places: Arc::new(Semaphore::new(MAX_AT_ONCE)),
            shares: Arc::default(),
            hasher: RandomState::new(),
        }
    }

    pub(crate) fn line(&self, key: &ApiKey) -> Line {
        let id = self.hasher.hash_one(key.expose());
        let mut shares = self.shares.lock().unwrap_or_else(PoisonError::into_inner);
        shares.retain(|_, share| share.strong_count() > 0);
        let share = shares.get(&id).and_then(Weak::upgrade).unwrap_or_else(|| {
            let share = Arc::new(Semaphore::new(MAX_OF_A_KEY));
            shares.insert(id, Arc::downgrade(&share));
            share
        });
        Line {
            agent: self.agent.clone(),
            places: Arc::clone(&self.places),
            share,
        }
    }
}

impl Line {
    pub(crate) fn is_full(&self) -> bool {
        self.share.available_permits() == 0 || self.places.available_permits() == 0
    }
}

fn failure(error: ureq::Error) -> TransportError {
    match error {
        ureq::Error::Timeout(_) => TransportError::timeout(error),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => TransportError::connect(error),
        ureq::Error::Io(error) => TransportError::io(error),
        error => TransportError::other(error),
    }
}

impl Line {
    /// Sends it once there is a place, on a thread of its own, and reads the
    /// whole answer. It takes `timeout` at most, from then.
    pub(crate) async fn run(
        &self,
        request: http::Request<Vec<u8>>,
        timeout: Duration,
    ) -> Result<http::Response<Vec<u8>>, TransportError> {
        let agent = self.agent.clone();
        // Its own first: whoever waits for it takes no place of the others.
        let share = Arc::clone(&self.share).acquire_owned().await;
        let share = share.map_err(TransportError::other)?;
        let place = Arc::clone(&self.places).acquire_owned().await;
        let place = place.map_err(TransportError::other)?;
        let (parts, body) = request.into_parts();
        let sent = tokio::task::spawn_blocking(move || {
            // Until the answer comes, even if nobody waits for it any more.
            let _places = (share, place);
            let response = if body.is_empty() {
                let request = agent.configure_request(http::Request::from_parts(parts, ()));
                agent.run(request.timeout_global(Some(timeout)).build())
            } else {
                let request = agent.configure_request(http::Request::from_parts(parts, body));
                agent.run(request.timeout_global(Some(timeout)).build())
            };
            let (parts, mut body) = response.map_err(failure)?.into_parts();
            let body = body
                .with_config()
                .limit(MAX_ANSWER_BYTES)
                .read_to_vec()
                .map_err(failure)?;
            Ok(http::Response::from_parts(parts, body))
        });
        sent.await.map_err(TransportError::other)?
    }
}

impl HttpClient for Line {
    async fn send(
        &self,
        request: http::Request<Body>,
        _: AttemptOptions,
    ) -> Result<http::Response<Body>, TransportError> {
        let (parts, body) = request.into_parts();
        let body = body
            .try_into_bytes()
            .map_err(|_| TransportError::other("the request is not in memory"))?;
        let request = http::Request::from_parts(parts, body.to_vec());
        Ok(self.run(request, TIMEOUT).await?.map(Body::from))
    }
}
