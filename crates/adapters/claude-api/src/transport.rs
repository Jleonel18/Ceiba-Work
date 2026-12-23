//! The official client over `ureq`, the HTTP client Ceiba already has.

use std::sync::Arc;
use std::time::Duration;

use anthropic::transport::{AttemptOptions, Body, HttpClient, TransportError, http};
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

#[derive(Debug, Clone)]
pub(crate) struct Transport {
    agent: Agent,
    places: Arc<Semaphore>,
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
        }
    }

    pub(crate) fn is_full(&self) -> bool {
        self.places.available_permits() == 0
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

impl HttpClient for Transport {
    async fn send(
        &self,
        request: http::Request<Body>,
        _: AttemptOptions,
    ) -> Result<http::Response<Body>, TransportError> {
        let agent = self.agent.clone();
        let place = Arc::clone(&self.places).acquire_owned().await;
        let place = place.map_err(TransportError::other)?;
        let (parts, body) = request.into_parts();
        let body = body
            .try_into_bytes()
            .map_err(|_| TransportError::other("the request is not in memory"))?;
        let sent = tokio::task::spawn_blocking(move || {
            // Until the answer comes, even if nobody waits for it any more.
            let _place = place;
            let response = if body.is_empty() {
                agent.run(http::Request::from_parts(parts, ()))
            } else {
                agent.run(http::Request::from_parts(parts, body.to_vec()))
            };
            let (parts, mut body) = response.map_err(failure)?.into_parts();
            let body = body
                .with_config()
                .limit(MAX_ANSWER_BYTES)
                .read_to_vec()
                .map_err(failure)?;
            Ok(http::Response::from_parts(parts, Body::from(body)))
        });
        sent.await.map_err(TransportError::other)?
    }
}
