//! Acceptance tests (BDD) of the HTTP adapter.
//!
//! Runs every Gherkin scenario under `tests/features/` against the real
//! router, with real HTTP requests and in-memory adapters instead of a
//! database. Requests go through the router as a service, without opening
//! a port.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod activation;
mod activity;
mod administration;
mod ai;
mod attachments;
mod backlog;
mod bulk;
mod comments;
mod csv;
mod email;
mod filters;
mod founding;
mod github;
mod health;
mod joining;
mod leaving;
mod local;
mod logs;
mod mcp;
mod metrics;
mod mvp;
mod notifications;
mod ownership;
mod plugins;
mod renaming;
mod reports;
mod request_id;
mod rules;
mod search;
mod steps;
mod support;
mod versions;
mod watchers;

use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;

use axum::Router;
use axum::http::HeaderMap;
use ceiba_http::HttpConfig;
use cucumber::World;
use logs::CapturedLogs;
use support::TestPorts;

/// A browser of the scenario: a cookie jar with the session cookie it was
/// given.
#[derive(Debug, Default, Clone)]
pub struct Browser {
    /// The value of the last session cookie the server gave it. It stays
    /// after the server tells the browser to delete the cookie, so a step
    /// can replay it and prove it no longer works.
    pub token: Option<String>,
    /// Whether the server told it to delete the cookie: then it no longer
    /// sends it.
    pub cookie_deleted: bool,
    /// The session it started, as the server named it.
    pub session_id: Option<String>,
    /// The address its requests come from, when the scenario names one.
    pub address: Option<IpAddr>,
    /// The mark of known device the server gave it (E1-11), with the path
    /// of its cookie: it only goes with the requests below that path.
    pub device: Option<DeviceCookie>,
}

/// The device cookie a browser keeps.
#[derive(Debug, Clone)]
pub struct DeviceCookie {
    pub value: String,
    pub path: String,
}

impl Browser {
    /// The cookie it sends with its requests, if it has one.
    pub fn cookie(&self) -> Option<&str> {
        self.token.as_deref().filter(|_| !self.cookie_deleted)
    }

    /// The device cookie it sends to `path`, if it has one whose path
    /// covers it (RFC 6265, 5.1.4).
    pub fn device_cookie_for(&self, path: &str) -> Option<&str> {
        let device = self.device.as_ref()?;
        let covered = path == device.path
            || path
                .strip_prefix(device.path.as_str())
                .is_some_and(|rest| device.path.ends_with('/') || rest.starts_with('/'));
        covered.then_some(device.value.as_str())
    }
}

/// A personal token (E1-12), as the API gave it.
#[derive(Debug)]
pub struct AccessToken {
    pub id: String,
    pub token: String,
}

/// What the server answered to one request.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    pub headers: HeaderMap,
    /// The body as it was sent.
    pub text: String,
    /// The body, when it is JSON.
    pub json: Option<serde_json::Value>,
}

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(World)]
#[world(init = Self::new)]
pub struct HttpWorld {
    pub ports: Arc<TestPorts>,
    /// The configuration `app` was built with, so a step can rebuild it
    /// with another limit on the same storage.
    pub config: HttpConfig,
    pub app: Router,
    /// What the requests of the scenario logged (E19-1).
    pub logs: CapturedLogs,
    /// The level the logs are captured at, as `CEIBA_LOG` would say it.
    pub log_level: String,
    pub browsers: HashMap<String, Browser>,
    /// The answer to the last request of a step.
    pub last: Option<Answer>,
    /// The browser that asked for the unread ones of each organization (E9-3).
    pub asked_by: Option<String>,
    /// The answers to the requests a step sent at the same time, or one
    /// after another in a batch.
    pub simultaneous: Vec<Answer>,
    /// The path of the transfer a window that was not refreshed still shows.
    pub seen_transfer: Option<String>,
    /// Requests still waiting for their answer, held inside a password
    /// check.
    pub in_flight: Vec<tokio::task::JoinHandle<Answer>>,
    /// The organization the scenario is about, as the API names it.
    pub organization: Option<String>,
    /// The last one-time code to reset a password the API handed out.
    pub reset_code: Option<String>,
    /// The identifier the API gave each project the scenario created, by
    /// key: the routes of projects carry identifiers, not keys (D30).
    pub projects: HashMap<String, String>,
    /// The identifier the API gave each issue the scenario created, by key
    /// (D43).
    pub issue_ids: HashMap<String, String>,
    /// Where each attached file is, by name: `{issue}/attachments/{id}`
    /// (E4-6).
    pub files: HashMap<String, String>,
    /// The rank each issue had when the scenario noted it, by key (E5-4).
    pub ranks: HashMap<String, String>,
    /// The identifier the API gave each sprint the scenario created, by
    /// name (E6-1).
    pub sprint_ids: HashMap<String, String>,
    /// The same for the versions (E7-1), by the name they were created with.
    pub version_ids: HashMap<String, String>,
    /// The same for the saved filters (E8-2).
    pub filter_ids: HashMap<String, String>,
    /// The personal tokens the scenario created, by name (E1-12).
    pub access_tokens: HashMap<String, AccessToken>,
    /// The latest repository of GitHub connected (E12-1).
    github_repository: Option<String>,
    /// The identifiers of the history entries of the pages read so far
    /// (E4-7, D50).
    pub history_seen: Vec<String>,
}

/// The level of the logs when the scenario does not say another, the
/// default of `CEIBA_LOG` (D64).
const DEFAULT_LOG_LEVEL: &str = "info";

/// More password checks at once than any scenario sends.
const UNLIMITED_PASSWORD_CHECKS: usize = 1024;

impl HttpWorld {
    fn new() -> Self {
        let ports = Arc::new(TestPorts::default());
        let config = HttpConfig {
            // The default is the machine's parallelism, so a scenario that
            // sends many logins at once would meet a different limit on
            // each machine (on 4 cores, 21 at once get `server_busy`).
            // Only the scenarios that say so ("comprueba como mucho N
            // contraseñas a la vez") limit the checks.
            max_password_checks: UNLIMITED_PASSWORD_CHECKS,
            ..HttpConfig::default()
        };
        let logs = CapturedLogs::default();
        let log_level = DEFAULT_LOG_LEVEL.to_owned();
        Self {
            app: logs::capturing(
                ceiba_http::router(Arc::clone(&ports), config.clone()),
                &logs,
                &log_level,
            ),
            config,
            ports,
            logs,
            log_level,
            browsers: HashMap::new(),
            last: None,
            simultaneous: Vec::new(),
            seen_transfer: None,
            in_flight: Vec::new(),
            organization: None,
            asked_by: None,
            reset_code: None,
            projects: HashMap::new(),
            issue_ids: HashMap::new(),
            files: HashMap::new(),
            ranks: HashMap::new(),
            sprint_ids: HashMap::new(),
            version_ids: HashMap::new(),
            filter_ids: HashMap::new(),
            access_tokens: HashMap::new(),
            github_repository: None,
            history_seen: Vec::new(),
        }
    }

    /// Rebuilds the router with `config`, on the same storage. The limits
    /// of the router start again.
    /// The API over other ports, with nothing stored.
    pub fn reinstall(&mut self, ports: TestPorts) {
        self.ports = Arc::new(ports);
        self.reconfigure(self.config.clone());
    }

    pub fn reconfigure(&mut self, config: HttpConfig) {
        self.app = logs::capturing(
            ceiba_http::router(Arc::clone(&self.ports), config.clone()),
            &self.logs,
            &self.log_level,
        );
        self.config = config;
    }
}

/// No scenario leaves a password check held behind it, even one that
/// failed half way: a held check blocks a thread.
impl Drop for HttpWorld {
    fn drop(&mut self) {
        self.ports.hasher.open();
    }
}

impl fmt::Debug for HttpWorld {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpWorld")
            .field("browsers", &self.browsers)
            .field("last", &self.last)
            .field("simultaneous", &self.simultaneous)
            .field("organization", &self.organization)
            .finish_non_exhaustive()
    }
}

#[tokio::main]
async fn main() {
    HttpWorld::cucumber()
        // A step without a definition is a failure, not a silent skip.
        .fail_on_skipped()
        // `@pendiente`: scenarios written before the part of the story that
        // makes them pass (BDD, CLAUDE.md); that part removes the tag.
        .filter_run_and_exit(
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features"),
            |feature, rule, scenario| {
                !feature
                    .tags
                    .iter()
                    .chain(rule.iter().flat_map(|rule| &rule.tags))
                    .chain(&scenario.tags)
                    .any(|tag| tag == "pendiente")
            },
        )
        .await;
}
