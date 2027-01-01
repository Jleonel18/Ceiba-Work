//! The routes of the API, one small module per resource.
//!
//! A handler reads the request (`JsonBody`, `PathParams`, and `Actor` when
//! it acts as an account, or `CurrentSession` when it needs the session
//! itself), builds its use case from the
//! ports, awaits it and turns the result into a response; a use-case error
//! becomes an `ApiError` with `?` (see `error_mapping`). It never decides a
//! permission: the use case does.

mod access_tokens;
mod account;
mod accounts;
mod activity;
mod administration;
mod ai;
mod attachments;
mod bulk;
mod comments;
mod csv;
mod email;
mod filters;
mod github;
mod health;
mod history;
mod issues;
mod mcp;
mod me;
mod members;
mod metrics;
mod notifications;
mod organizations;
mod ownership_transfer;
mod password_resets;
mod plugins;
mod projects;
mod reports;
mod search;
mod server;
mod sessions;
mod sprints;
mod team_code;
mod versions;
mod watchers;
mod workflow;
mod workspace;

use std::sync::Arc;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::header::{CACHE_CONTROL, HeaderValue};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{any, delete, get, post, put};
use ceiba_issues::domain::MAX_ATTACHMENT_BYTES;
use ceiba_search::domain::MAX_IMPORT_BYTES;

use crate::config::HttpConfig;
use crate::error;
use crate::json::MAX_BODY_BYTES;
use crate::metrics::HttpMetrics;
use crate::observe;
use crate::origin;
use crate::ports::{
    AiPorts, EmailPorts, GitHubPorts, IdentityPorts, IssuePorts, McpPorts, PluginPorts,
};
use crate::state::AppState;
use crate::throttle::{self, ClientAddresses, PasswordChecks};

/// Every route lives under this prefix.
pub const API_PREFIX: &str = "/api/v1";

/// The API of the server, generic over the ports it calls the use cases
/// with.
///
/// Serve it with `into_make_service_with_connect_info::<SocketAddr>()`:
/// the limit per client address reads the address of the connection from
/// there. Without it (and without `client_address_header`), every request
/// without session shares one budget.
///
/// The guards of a request without session, in order (E1-11, D28):
///
/// 1. the cross-site check (`origin`), outermost;
/// 2. the budget of its client address (`throttle::count_client_request`),
///    spent before anything else is done for it;
/// 3. the body: at most [`MAX_BODY_BYTES`], then valid JSON (`JsonBody`);
/// 4. a place to check a password (`PasswordChecks`), taken by the handler;
/// 5. the use case, which applies the limit per account (`LogIn`).
///
/// Each guard only spends what the ones before it let through: a refused
/// request never reads a body or occupies a password check.
///
/// In local mode ([`HttpConfig::local_mode`], D63) the routes without
/// session and those only of the server are left out, so they answer 404
/// like any unknown path, and `POST /workspace` is added. With nobody to
/// sign in, there is no budget per client address either.
pub fn router<P: EmailPorts>(ports: Arc<P>, config: HttpConfig) -> Router {
    let config = Arc::new(config);
    let metrics = Arc::new(HttpMetrics::new());
    let state = AppState {
        ports,
        password_checks: Arc::new(PasswordChecks::new(config.max_password_checks)),
        client_addresses: Arc::new(ClientAddresses::new(
            config.requests_per_minute_without_session,
            config.client_address_header.as_deref(),
        )),
        metrics: Arc::clone(&metrics),
        config: Arc::clone(&config),
    };
    let api = if config.local_mode {
        open::<P>()
            .merge(local_only::<P>())
            .merge(with_actor::<P>())
            .merge(search_routes::<P>())
            .merge(insights_routes::<P>())
    } else {
        let api = open::<P>()
            .merge(without_session(state.clone()))
            .merge(with_actor::<P>())
            .merge(search_routes::<P>())
            .merge(insights_routes::<P>())
            .merge(server_only::<P>());
        if config.metrics_token.is_some() {
            api.route("/metrics", get(metrics::scrape::<P>))
        } else {
            api
        }
    };
    let observation = observe::Observation {
        addresses: Arc::clone(&state.client_addresses),
        metrics,
    };
    Router::new()
        .nest(API_PREFIX, api)
        .fallback(error::route_not_found)
        .method_not_allowed_fallback(error::method_not_allowed)
        .with_state(state)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        // A write from another site is refused before anything else runs.
        .layer(middleware::from_fn_with_state(
            config,
            origin::reject_cross_site,
        ))
        // Outermost: every request is logged, refused ones included (D64).
        .layer(middleware::from_fn_with_state(
            observation,
            observe::log_requests,
        ))
}

/// The routes anyone may call that check no password and no secret: they
/// spend no budget of the client address.
fn open<P: PluginPorts>() -> Router<AppState<P>> {
    Router::new()
        .route("/server", get(server::show::<P>))
        .route("/plugins", get(plugins::catalogue::<P>))
        .route("/health/live", get(health::live))
        .route("/health/ready", get(health::ready::<P>))
}

/// The routes that need no session. They check a password or a secret, so
/// every request to any of them spends the one budget of its client
/// address. The layer wraps these routes only: the same paths with other
/// methods (`GET /sessions`) and every route with session never spend it.
fn without_session<P: IdentityPorts>(state: AppState<P>) -> Router<AppState<P>> {
    Router::new()
        .route("/organizations", post(organizations::found::<P>))
        .route("/accounts", post(accounts::register::<P>))
        .route("/sessions", post(sessions::log_in::<P>))
        .route("/sessions/reactivation", post(sessions::reactivate::<P>))
        .route("/password-resets", post(password_resets::complete::<P>))
        .layer(middleware::from_fn_with_state(
            state,
            throttle::count_client_request::<P>,
        ))
}

/// The routes of local mode only (D63). The local account is the only
/// person, so opening the workspace needs no session and spends no budget.
fn local_only<P: IdentityPorts>() -> Router<AppState<P>> {
    Router::new()
        .route("/workspace", post(workspace::open::<P>))
        // Without its route, `join` would be taken for a project of
        // `/organizations/{org}/projects/{project}` and answer 405.
        .route(
            "/organizations/{org}/projects/join",
            any(error::route_not_found),
        )
}

/// The routes of the server that act as the account of the session and
/// make no sense with a single person (D63): sessions, the password,
/// deactivating the account, founding one more organization (E18-1), joining
/// another one (E18-2), renaming it (E18-8), leaving it
/// (E18-9), the team code, expelling, appointing admins,
/// administering any project (E3-4), and the project's code and members.
/// Also what is reached from outside: `/mcp`, with a personal token, and
/// those tokens (D73).
fn server_only<P: McpPorts>() -> Router<AppState<P>> {
    Router::new()
        .route("/mcp", post(mcp::receive::<P>))
        .route(
            "/organizations/{org}/access-tokens",
            get(access_tokens::list::<P>).post(access_tokens::create::<P>),
        )
        .route(
            "/organizations/{org}/access-tokens/{id}",
            delete(access_tokens::revoke::<P>),
        )
        .route("/sessions", get(sessions::list::<P>))
        .route("/sessions/current", delete(sessions::log_out_current::<P>))
        .route("/sessions/{id}", delete(sessions::log_out::<P>))
        .route("/account/password", put(account::change_password::<P>))
        .route("/account/deactivation", post(account::deactivate::<P>))
        .route(
            "/account/organizations",
            post(organizations::found_another::<P>),
        )
        .route(
            "/account/notifications",
            get(notifications::show_unread::<P>),
        )
        .route("/organizations/join", post(organizations::join::<P>))
        .route("/organizations/{org}/name", put(organizations::rename::<P>))
        .route(
            "/organizations/{org}/departure",
            post(organizations::leave::<P>),
        )
        .route("/organizations/{org}/members", get(members::list::<P>))
        .route(
            "/organizations/{org}/team-code",
            get(team_code::show::<P>).post(team_code::regenerate::<P>),
        )
        .route(
            "/organizations/{org}/members/{username}/password-reset",
            post(password_resets::issue::<P>),
        )
        .route(
            "/organizations/{org}/members/{username}/expulsion",
            post(members::expel::<P>).delete(members::readmit::<P>),
        )
        .route(
            "/organizations/{org}/members/{username}/role",
            put(members::change_role::<P>),
        )
        .route(
            "/organizations/{org}/ownership-transfer",
            get(ownership_transfer::show::<P>).post(ownership_transfer::offer::<P>),
        )
        .route(
            "/organizations/{org}/ownership-transfer/{transfer}",
            delete(ownership_transfer::cancel::<P>),
        )
        .route(
            "/organizations/{org}/ownership-transfer/{transfer}/acceptance",
            post(ownership_transfer::accept::<P>),
        )
        .route(
            "/organizations/{org}/ownership-transfer/{transfer}/rejection",
            post(ownership_transfer::reject::<P>),
        )
        .route(
            "/organizations/{org}/administration/projects",
            get(administration::list::<P>),
        )
        .route(
            "/organizations/{org}/administration/projects/{project}",
            post(administration::become_admin::<P>),
        )
        .route(
            "/organizations/{org}/projects/join",
            post(projects::join::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/code",
            get(projects::view_code::<P>).post(projects::regenerate_code::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/members",
            get(projects::list_members::<P>).post(projects::add_member::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/members/{account}",
            put(projects::change_member_role::<P>).delete(projects::remove_member::<P>),
        )
}

/// The search of issues, the saved filters (E8-1, E8-2) and the CSV files
/// (E8-5), in both modes.
fn search_routes<P: EmailPorts>() -> Router<AppState<P>> {
    Router::new()
        .route(
            "/organizations/{org}/projects/{project}/search",
            get(search::run::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/export",
            get(csv::export::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/import",
            post(csv::import::<P>).layer(DefaultBodyLimit::max(MAX_IMPORT_BYTES)),
        )
        .route(
            "/organizations/{org}/projects/{project}/filters",
            get(filters::list::<P>).post(filters::create::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/filters/{filter}",
            put(filters::edit::<P>).delete(filters::delete::<P>),
        )
}

/// What the insights module tells of a project (E10-2), in both modes.
fn insights_routes<P: EmailPorts>() -> Router<AppState<P>> {
    Router::new()
        .route(
            "/organizations/{org}/projects/{project}/activity",
            get(activity::list::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/reports",
            get(reports::show::<P>),
        )
}

/// The routes that act as an account ([`crate::session::Actor`]): the one
/// of the session on a server, the local account in local mode.
fn with_actor<P: EmailPorts>() -> Router<AppState<P>> {
    Router::new()
        .route("/me", get(me::show::<P>))
        .route(
            "/organizations/{org}/plugins",
            get(plugins::show::<P>).put(plugins::choose::<P>),
        )
        .route(
            "/organizations/{org}/plugins/{plugin}/data",
            delete(plugins::erase_data::<P>),
        )
        .route(
            "/organizations/{org}/plugins/{plugin}/download",
            post(plugins::download::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/plugins",
            get(plugins::show_in_project::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/plugins/{plugin}",
            put(plugins::turn_in_project::<P>),
        )
        .route(
            "/organizations/{org}/email",
            get(email::show::<P>).put(email::change::<P>),
        )
        .route(
            "/organizations/{org}/notifications",
            get(notifications::show::<P>),
        )
        .route(
            "/organizations/{org}/notifications/read",
            post(notifications::mark_read::<P>),
        )
        .route(
            "/organizations/{org}/projects",
            get(projects::list::<P>).post(projects::create::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}",
            get(projects::open::<P>)
                .put(projects::edit::<P>)
                .delete(projects::delete::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/rules",
            put(projects::change_rules::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues",
            get(issues::list::<P>).post(issues::create::<P>),
        )
        // Static segments win over `/issues/{issue}`; no issue is called
        // like them.
        .route(
            "/organizations/{org}/projects/{project}/issues/changes",
            post(bulk::change::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/deletions",
            post(bulk::delete::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/sprints",
            get(sprints::list::<P>).post(sprints::create::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/sprints/{sprint}",
            put(sprints::edit::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/sprints/{sprint}/start",
            post(sprints::start::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/sprints/{sprint}/close",
            post(sprints::close::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/versions",
            get(versions::list::<P>).post(versions::create::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/versions/{version}",
            put(versions::edit::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/versions/{version}/release",
            post(versions::release::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}",
            put(issues::edit::<P>).delete(issues::delete::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/status",
            put(issues::transition::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/rank",
            put(issues::rank::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/comments",
            get(comments::list::<P>).post(comments::add::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/attachments",
            post(attachments::add::<P>)
                .layer(DefaultBodyLimit::max(MAX_ATTACHMENT_BYTES))
                .get(attachments::list::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/attachments/{attachment}",
            get(attachments::content::<P>).delete(attachments::remove::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow",
            get(workflow::show::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/statuses",
            post(workflow::add_status::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/statuses/{status}",
            delete(workflow::remove_status::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/statuses/{status}/name",
            put(workflow::rename_status::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/statuses/{status}/category",
            put(workflow::change_category::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/order",
            put(workflow::reorder::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/columns",
            put(workflow::configure_columns::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/mode",
            put(workflow::set_board_mode::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/workflow/default-done",
            put(workflow::set_default_done::<P>),
        )
        .merge(github::<P>())
        .merge(ai::<P>())
        .merge(watchers_and_history::<P>())
}

/// The AI plugin (E14, D76).
fn ai<P: AiPorts>() -> Router<AppState<P>> {
    Router::new()
        .route(
            "/organizations/{org}/ai",
            get(ai::show::<P>)
                .put(ai::connect::<P>)
                .delete(ai::disconnect::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/ai",
            post(ai::ask::<P>)
                .layer(DefaultBodyLimit::max(ai::MAX_CONVERSATION_BYTES))
                .get(ai::show_in_project::<P>),
        )
}

/// The GitHub plugin (E12, D74).
fn github<P: GitHubPorts>() -> Router<AppState<P>> {
    Router::new()
        .route(
            "/organizations/{org}/projects/{project}/github",
            get(github::list::<P>).post(github::connect::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/github/{repository}",
            delete(github::disconnect::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/github/{repository}/sync",
            post(github::sync::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/github",
            get(github::of_issue::<P>),
        )
}

fn watchers_and_history<P: IssuePorts>() -> Router<AppState<P>> {
    Router::new()
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/watchers",
            get(watchers::list::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/watchers/me",
            put(watchers::watch::<P>).delete(watchers::unwatch::<P>),
        )
        .route(
            "/organizations/{org}/projects/{project}/issues/{issue}/history",
            get(history::list::<P>),
        )
        .route_layer(middleware::from_fn(no_store))
}

async fn no_store(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}
