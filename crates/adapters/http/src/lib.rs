//! HTTP adapter (E13-3, D27): the JSON API under `/api/v1`, translated to
//! the use cases of the modules.
//!
//! It authenticates and then calls use cases; it never authorizes on its
//! own, never compares roles and never calls a repository for a business
//! decision. Permissions, and whatever must be atomic, are decided by the
//! use cases and their saves (D22, D25, D26).
//!
//! It is generic over the ports ([`IdentityPorts`], [`ProjectPorts`] and [`WorkflowPorts`]), so it knows nothing of
//! PostgreSQL or Argon2id: the composition root (`apps/server`) plugs in the
//! real adapters, and the scenarios plug in the in-memory ones.
//!
//! Layout:
//!
//! - `ports`: the bundle of port implementations the adapter is generic
//!   over.
//! - `config`: what the composition root decides (cookies, origins,
//!   policies).
//! - `routes`: one small module per resource, each with its handlers.
//! - `error` and `error_mapping`: the one error response of the adapter and
//!   the translation of every use-case error to it.
//! - `session` and `cookie`: authentication from the session cookie, or as
//!   the local account in local mode (D63).
//! - `bearer`: authentication from a token in `Authorization`, for what is
//!   not a browser (D65, D73).
//! - `origin`: rejection of writes from other sites.
//! - `observe`: the log line of each request and its security events
//!   (E19-1, D64).
//! - `metrics`: the counts and times of the requests, published in the
//!   Prometheus format to the holder of the metrics token (E19-4, D65).
//! - `json`: JSON bodies whose rejections use the standard error format.
//! - `throttle`: the limits of E1-11 (D28): per client address and password
//!   checks at the same time.

mod bearer;
mod config;
mod cookie;
mod error;
mod error_mapping;
mod json;
mod metrics;
mod observe;
mod origin;
mod ports;
mod routes;
mod session;
mod state;
mod throttle;
mod wire;

pub use config::{
    DEFAULT_ATTACHMENT_BYTES_PER_ORGANIZATION, HttpConfig, InvalidMetricsToken,
    MIN_METRICS_TOKEN_LENGTH, MetricsToken,
};
pub use ports::{
    AiPorts, EmailPorts, GitHubPorts, IdentityPorts, InsightsPorts, IssuePorts, McpPorts,
    NotificationPorts, PlanningPorts, PluginPorts, ProjectPorts, SearchPorts, WorkflowPorts,
};
pub use routes::{API_PREFIX, router};
