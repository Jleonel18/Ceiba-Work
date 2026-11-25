//! The history of an issue (E4-7, D50).

use axum::Json;
use axum::extract::State;
use axum::http::HeaderName;
use ceiba_issues::application::ListIssueHistory;
use ceiba_issues::domain::IssueEvent;
use serde::Serialize;

use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::IssuePorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum HistoryEntryResponse {
    Created {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        title: String,
        issue_type: &'static str,
        status_id: String,
        status_name: String,
    },
    FieldChanged {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        field: &'static str,
        old_value: Option<String>,
        new_value: Option<String>,
    },
    Transitioned {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        from_status_id: String,
        from_status_name: String,
        to_status_id: String,
        to_status_name: String,
    },
    Commented {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        comment_id: String,
    },
}

impl HistoryEntryResponse {
    fn from_event(event: IssueEvent) -> Option<Self> {
        match event {
            IssueEvent::IssueCreated {
                event_id,
                issue_type,
                title,
                status_id,
                status_name,
                account_id,
                occurred_at,
                ..
            } => Some(Self::Created {
                event_id: wire::id(event_id),
                actor_id: wire::id(account_id.as_id()),
                occurred_at: wire::instant(occurred_at),
                title: title.as_str().to_owned(),
                issue_type: wire::issue_type(issue_type),
                status_id: wire::id(status_id.as_id()),
                status_name,
            }),
            IssueEvent::IssueFieldChanged {
                event_id,
                field,
                old_value,
                new_value,
                account_id,
                occurred_at,
                ..
            } => Some(Self::FieldChanged {
                event_id: wire::id(event_id),
                actor_id: wire::id(account_id.as_id()),
                occurred_at: wire::instant(occurred_at),
                field: field.as_str(),
                old_value,
                new_value,
            }),
            IssueEvent::IssueTransitioned {
                event_id,
                from_status_id,
                from_status_name,
                to_status_id,
                to_status_name,
                account_id,
                occurred_at,
                ..
            } => Some(Self::Transitioned {
                event_id: wire::id(event_id),
                actor_id: wire::id(account_id.as_id()),
                occurred_at: wire::instant(occurred_at),
                from_status_id: wire::id(from_status_id.as_id()),
                from_status_name,
                to_status_id: wire::id(to_status_id.as_id()),
                to_status_name,
            }),
            IssueEvent::CommentAdded {
                event_id,
                comment_id,
                account_id,
                occurred_at,
                ..
            } => Some(Self::Commented {
                event_id: wire::id(event_id),
                actor_id: wire::id(account_id.as_id()),
                occurred_at: wire::instant(occurred_at),
                comment_id: wire::id(comment_id.as_id()),
            }),
            IssueEvent::IssueWatched { .. }
            | IssueEvent::IssueUnwatched { .. }
            | IssueEvent::IssueDeleted { .. } => None,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct HistoryResponse {
    entries: Vec<HistoryEntryResponse>,
}

/// `GET /organizations/{org}/projects/{project}/issues/{issue}/history`.
pub(crate) async fn list<P: IssuePorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
) -> Result<([(HeaderName, String); 1], Json<HistoryResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    let history = ListIssueHistory::new(ports.issues(), ports.issue_access())
        .execute(actor, organization, project, issue)
        .await?;
    Ok((
        [session::no_store()],
        Json(HistoryResponse {
            entries: history
                .into_iter()
                .filter_map(HistoryEntryResponse::from_event)
                .collect(),
        }),
    ))
}
