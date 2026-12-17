//! Whether the storage answers (D65). Not a business concept: the readiness
//! probe of the API asks it, so a load balancer stops sending requests to an
//! instance that cannot reach its database.

use std::future::Future;

/// The storage did not answer. The message is for the logs only: it names
/// the failure, never a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageUnavailable {
    pub message: String,
}

/// Whether the storage answers a trivial question now. It reads and writes
/// nothing.
pub trait StorageHealth {
    /// `Ok` if the storage answered; the caller bounds how long it waits.
    fn check(&self) -> impl Future<Output = Result<(), StorageUnavailable>> + Send;
}
