//! `/organizations/{org}/notifications`: the bell of whoever asks (E9-2,
//! D72). And `/account/notifications`: how many they have unread in each of
//! their organizations (E9-3, D110).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_kernel::Id;
use ceiba_notifications::application::{
    BELL_SIZE, Bell, BellError, BellItem, CountUnread, MarkNotificationsRead, ViewBell,
};
use ceiba_notifications::domain::{AccountId, NotificationId, OrganizationId};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::error_mapping;
use crate::json::{JsonBody, PathParams};
use crate::ports::NotificationPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct BellResponse {
    /// Whether the organization uses the plugin: without it there is no bell.
    on: bool,
    unread: usize,
    /// The newest first.
    notifications: Vec<NotificationResponse>,
}

#[derive(Serialize)]
struct NotificationResponse {
    id: String,
    /// `assigned`, `mentioned`, `commented` or `status_changed`.
    reason: &'static str,
    /// The name of the new status, only with `status_changed`.
    status: Option<String>,
    /// The username of who did it.
    actor: String,
    project_id: String,
    issue_id: String,
    issue_key: String,
    issue_title: String,
    occurred_at: String,
    read: bool,
}

impl From<BellItem> for NotificationResponse {
    fn from(item: BellItem) -> Self {
        let shown = item.notification;
        Self {
            id: wire::id(shown.id.as_id()),
            reason: shown.reason.id(),
            status: shown.reason.status().map(str::to_owned),
            actor: shown.actor_name,
            project_id: wire::id(shown.project_id.as_id()),
            issue_id: wire::id(shown.issue_id.as_id()),
            issue_key: item.issue_key,
            issue_title: shown.issue_title,
            occurred_at: wire::instant(shown.occurred_at),
            read: shown.read_at.is_some(),
        }
    }
}

fn place(organization: &str, actor: &Actor) -> Result<(AccountId, OrganizationId), ApiError> {
    Ok((
        AccountId::new(actor.account_id.as_id()),
        OrganizationId::new(wire::organization_id(organization)?.as_id()),
    ))
}

/// `GET /organizations/{org}/notifications`.
pub(crate) async fn show<P: NotificationPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
) -> Result<([(HeaderName, String); 1], Json<BellResponse>), ApiError> {
    let (actor, organization) = place(&organization, &actor)?;
    let ports = &*state.ports;
    let bell = ViewBell::new(ports.notifications(), ports.notifications_core())
        .execute(actor, organization)
        .await?;
    let (on, items) = match bell {
        Bell::Off => (false, Vec::new()),
        Bell::On(items) => (true, items),
    };
    let notifications: Vec<NotificationResponse> = items.into_iter().map(Into::into).collect();
    let unread = notifications.iter().filter(|shown| !shown.read).count();
    Ok((
        [session::no_store()],
        Json(BellResponse {
            on,
            unread,
            notifications,
        }),
    ))
}

#[derive(Serialize)]
pub(crate) struct UnreadResponse {
    /// Those that use the plugin.
    organizations: Vec<UnreadInResponse>,
}

#[derive(Serialize)]
struct UnreadInResponse {
    id: String,
    unread: usize,
}

/// `GET /account/notifications`, on the server only: the desktop has one
/// organization.
pub(crate) async fn show_unread<P: NotificationPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
) -> Result<([(HeaderName, String); 1], Json<UnreadResponse>), ApiError> {
    let ports = &*state.ports;
    let counts = CountUnread::new(ports.notifications(), ports.notifications_core())
        .execute(AccountId::new(actor.account_id.as_id()))
        .await
        .map_err(BellError::from)?;
    let organizations = counts
        .into_iter()
        .map(|one| UnreadInResponse {
            id: wire::id(one.organization.as_id()),
            unread: one.unread,
        })
        .collect();
    Ok((
        [session::no_store()],
        Json(UnreadResponse { organizations }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct ReadRequest {
    ids: Vec<String>,
}

/// `POST /organizations/{org}/notifications/read`: those of `ids`, at most
/// the ones a bell shows. What is not a notification of the person is
/// ignored.
pub(crate) async fn mark_read<P: NotificationPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<ReadRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1]), ApiError> {
    let (actor, organization) = place(&organization, &actor)?;
    if request.ids.len() > BELL_SIZE {
        return Err(error_mapping::too_many_notifications());
    }
    let ids: Vec<NotificationId> = request
        .ids
        .iter()
        .filter_map(|id| id.parse::<Id>().ok())
        .map(NotificationId::new)
        .collect();
    let ports = &*state.ports;
    MarkNotificationsRead::new(
        ports.notifications(),
        ports.notifications_core(),
        ports.clock(),
    )
    .execute(actor, organization, &ids)
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}
