//! The history of an issue (E4-7, D50).

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::HeaderName;
use ceiba_issues::application::ListIssueHistory;
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::Id;
use serde::Serialize;

use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::IssuePorts;
use crate::session::{self, Actor};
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
    /// A file was attached (E4-6, D82).
    Attached {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        attachment_id: String,
        file_name: String,
    },
    /// A file was removed (E4-6, D82).
    Detached {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        attachment_id: String,
        file_name: String,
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
            IssueEvent::AttachmentAdded {
                event_id,
                attachment_id,
                file_name,
                account_id,
                occurred_at,
                ..
            } => Some(Self::Attached {
                event_id: wire::id(event_id),
                actor_id: wire::id(account_id.as_id()),
                occurred_at: wire::instant(occurred_at),
                attachment_id: wire::id(attachment_id.as_id()),
                file_name,
            }),
            IssueEvent::AttachmentRemoved {
                event_id,
                attachment_id,
                file_name,
                account_id,
                occurred_at,
                ..
            } => Some(Self::Detached {
                event_id: wire::id(event_id),
                actor_id: wire::id(account_id.as_id()),
                occurred_at: wire::instant(occurred_at),
                attachment_id: wire::id(attachment_id.as_id()),
                file_name,
            }),
            IssueEvent::IssueWatched { .. }
            | IssueEvent::IssueUnwatched { .. }
            | IssueEvent::IssueRanked { .. }
            | IssueEvent::IssueDeleted { .. } => None,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct HistoryResponse {
    entries: Vec<HistoryEntryResponse>,
    /// The `after` of the next page, or `null` when no more follow (D50).
    next: Option<String>,
}

/// The page asked for: `?after=<event_id>&limit=<n>`, both optional. Their
/// values are a UUID and digits, which need no percent-decoding, so the
/// query is read by hand instead of adding axum's `query` feature. Other
/// names are ignored; a value that does not parse is 400
/// `malformed_request` (D50).
pub(super) fn page_asked(query: Option<&str>) -> Result<(Option<Id>, Option<usize>), ApiError> {
    let mut after = None;
    let mut limit = None;
    for pair in query.unwrap_or_default().split('&') {
        match pair.split_once('=') {
            Some(("after", value)) => {
                after = Some(
                    value
                        .parse::<Id>()
                        .map_err(|_| ApiError::malformed_request())?,
                );
            }
            Some(("limit", value)) => {
                limit = Some(
                    value
                        .parse::<usize>()
                        .map_err(|_| ApiError::malformed_request())?,
                );
            }
            _ => {}
        }
    }
    Ok((after, limit))
}

/// `GET /organizations/{org}/projects/{project}/issues/{issue}/history`.
pub(crate) async fn list<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
    RawQuery(query): RawQuery,
) -> Result<([(HeaderName, String); 1], Json<HistoryResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let (after, limit) = page_asked(query.as_deref())?;
    let ports = &*state.ports;
    let page = ListIssueHistory::new(ports.issues(), ports.issue_access())
        .execute(actor, organization, project, issue, after, limit)
        .await?;
    Ok((
        [session::no_store()],
        Json(HistoryResponse {
            entries: page
                .events
                .into_iter()
                .filter_map(HistoryEntryResponse::from_event)
                .collect(),
            next: page.next.map(wire::id),
        }),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::page_asked;

    #[test]
    fn the_page_is_read_from_the_query() {
        let cursor = "0193a9a0-0000-7000-8000-000000000001";
        assert_eq!(page_asked(None).unwrap(), (None, None));
        let (after, limit) = page_asked(Some(&format!("after={cursor}&limit=20"))).unwrap();
        assert_eq!(after.unwrap().to_string(), cursor);
        assert_eq!(limit, Some(20));
        assert_eq!(page_asked(Some("other=1")).unwrap(), (None, None));
    }

    #[test]
    fn a_value_that_does_not_parse_is_malformed() {
        for query in ["after=no-es-uuid", "limit=-1", "limit=muchas", "after="] {
            assert!(page_asked(Some(query)).is_err(), "{query}");
        }
    }
}
