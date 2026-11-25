use std::sync::Arc;

use crate::config::HttpConfig;
use crate::throttle::{AccountWrites, ClientAddresses, PasswordChecks};

/// What every handler gets: the ports to build the use cases with, the
/// configuration and the limits.
pub(crate) struct AppState<P> {
    pub(crate) ports: Arc<P>,
    pub(crate) config: Arc<HttpConfig>,
    pub(crate) password_checks: Arc<PasswordChecks>,
    pub(crate) client_addresses: Arc<ClientAddresses>,
    pub(crate) account_writes: Arc<AccountWrites>,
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
            account_writes: Arc::clone(&self.account_writes),
        }
    }
}
