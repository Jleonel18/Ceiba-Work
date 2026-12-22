use std::sync::Arc;

use crate::config::HttpConfig;
use crate::metrics::HttpMetrics;
use crate::throttle::{ClientAddresses, PasswordChecks};

/// What every handler gets: the ports to build the use cases with, the
/// configuration and the limits.
pub(crate) struct AppState<P> {
    pub(crate) ports: Arc<P>,
    pub(crate) config: Arc<HttpConfig>,
    pub(crate) password_checks: Arc<PasswordChecks>,
    pub(crate) client_addresses: Arc<ClientAddresses>,
    pub(crate) metrics: Arc<HttpMetrics>,
}

// Not derived: deriving would require `P: Clone`, and only the `Arc` is
// cloned.
impl<P> Clone for AppState<P> {
    fn clone(&self) -> Self {
        Self {
            ports: Arc::clone(&self.ports),
            config: Arc::clone(&self.config),
            password_checks: Arc::clone(&self.password_checks),
            client_addresses: Arc::clone(&self.client_addresses),
            metrics: Arc::clone(&self.metrics),
        }
    }
}
