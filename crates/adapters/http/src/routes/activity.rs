//! What happened in a project (E10-2, D96).

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::HeaderName;
use ceiba_insights::application::ListProjectActivity;
use ceiba_insights::domain::{
    Activity, BoardMode, Happening, IssueRef, IssueType, Role, StatusGroup,
};
use serde::Serialize;

use super::history::page_asked;
use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::InsightsPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

/// The issue an entry is about. The client writes its key with the one the
/// project has now.
#[derive(Serialize)]
struct IssueFields {
    issue_id: String,
    issue_number: u32,
}

impl From<IssueRef> for IssueFields {
    fn from(issue: IssueRef) -> Self {
        Self {
            issue_id: wire::id(issue.id.as_id()),
            issue_number: issue.number,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum HappeningResponse {
    IssueCreated {
        #[serde(flatten)]
        issue: IssueFields,
        issue_type: &'static str,
        title: String,
    },
    IssueChanged {
        #[serde(flatten)]
        issue: IssueFields,
        field: String,
        old_value: Option<String>,
        new_value: Option<String>,
    },
    IssueMoved {
        #[serde(flatten)]
        issue: IssueFields,
        from: String,
        to: String,
    },
    IssueCommented {
        #[serde(flatten)]
        issue: IssueFields,
    },
    FileAttached {
        #[serde(flatten)]
        issue: IssueFields,
        file_name: String,
    },
    FileRemoved {
        #[serde(flatten)]
        issue: IssueFields,
        file_name: String,
    },
    IssueDeleted {
        #[serde(flatten)]
        issue: IssueFields,
        title: String,
    },
    SprintCreated {
        name: String,
    },
    SprintEdited {
        name: String,
    },
    SprintStarted {
        name: String,
    },
    SprintClosed {
        name: String,
    },
    VersionCreated {
        name: String,
    },
    VersionEdited {
        name: String,
    },
    VersionReleased {
        name: String,
    },
    StatusAdded {
        name: String,
    },
    StatusRenamed {
        from: String,
        to: String,
    },
    StatusRegrouped {
        name: String,
        group: &'static str,
    },
    StatusRemoved {
        name: String,
    },
    BoardModeChanged {
        mode: &'static str,
    },
    ProjectCreated,
    ProjectEdited,
    ProjectRulesChanged,
    MemberAdded {
        account_id: String,
        role: &'static str,
    },
    MemberRoleChanged {
        account_id: String,
        role: &'static str,
    },
    MemberRemoved {
        account_id: String,
    },
}

pub(super) fn issue_type(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "epic",
        IssueType::Story => "story",
        IssueType::Task => "task",
        IssueType::Bug => "bug",
        IssueType::Subtask => "subtask",
    }
}

/// As the API names the modes of the board.
fn mode(mode: BoardMode) -> &'static str {
    match mode {
        BoardMode::Sprint => "sprint",
        BoardMode::Kanban => "kanban",
    }
}

fn role(role: Role) -> &'static str {
    match role {
        Role::Admin => "admin",
        Role::Member => "member",
        Role::ReadOnly => "read_only",
    }
}

/// As the API names the categories of the statuses.
pub(super) fn group(group: StatusGroup) -> &'static str {
    match group {
        StatusGroup::ToDo => "to_do",
        StatusGroup::InProgress => "in_progress",
        StatusGroup::Done => "done",
    }
}

impl From<Happening> for HappeningResponse {
    fn from(what: Happening) -> Self {
        match what {
            Happening::IssueCreated {
                issue,
                issue_type: created,
                title,
            } => Self::IssueCreated {
                issue: issue.into(),
                issue_type: issue_type(created),
                title,
            },
            Happening::IssueChanged {
                issue,
                field,
                old,
                new,
            } => Self::IssueChanged {
                issue: issue.into(),
                field,
                old_value: old,
                new_value: new,
            },
            Happening::IssueMoved { issue, from, to } => Self::IssueMoved {
                issue: issue.into(),
                from,
                to,
            },
            Happening::IssueCommented { issue } => Self::IssueCommented {
                issue: issue.into(),
            },
            Happening::FileAttached { issue, file_name } => Self::FileAttached {
                issue: issue.into(),
                file_name,
            },
            Happening::FileRemoved { issue, file_name } => Self::FileRemoved {
                issue: issue.into(),
                file_name,
            },
            Happening::IssueDeleted { issue, title } => Self::IssueDeleted {
                issue: issue.into(),
                title,
            },
            Happening::SprintCreated { name } => Self::SprintCreated { name },
            Happening::SprintEdited { name } => Self::SprintEdited { name },
            Happening::SprintStarted { name } => Self::SprintStarted { name },
            Happening::SprintClosed { name } => Self::SprintClosed { name },
            Happening::VersionCreated { name } => Self::VersionCreated { name },
            Happening::VersionEdited { name } => Self::VersionEdited { name },
            Happening::VersionReleased { name } => Self::VersionReleased { name },
            Happening::StatusAdded { name } => Self::StatusAdded { name },
            Happening::StatusRenamed { from, to } => Self::StatusRenamed { from, to },
            Happening::StatusRegrouped { name, group: to } => Self::StatusRegrouped {
                name,
                group: group(to),
            },
            Happening::StatusRemoved { name } => Self::StatusRemoved { name },
            Happening::BoardModeChanged { mode: to } => Self::BoardModeChanged { mode: mode(to) },
            Happening::ProjectCreated => Self::ProjectCreated,
            Happening::ProjectEdited => Self::ProjectEdited,
            Happening::ProjectRulesChanged => Self::ProjectRulesChanged,
            Happening::MemberAdded { account, role: as_ } => Self::MemberAdded {
                account_id: wire::id(account.as_id()),
                role: role(as_),
            },
            Happening::MemberRoleChanged { account, role: as_ } => Self::MemberRoleChanged {
                account_id: wire::id(account.as_id()),
                role: role(as_),
            },
            Happening::MemberRemoved { account } => Self::MemberRemoved {
                account_id: wire::id(account.as_id()),
            },
        }
    }
}

#[derive(Serialize)]
struct ActivityResponse {
    event_id: String,
    actor_id: String,
    occurred_at: String,
    #[serde(flatten)]
    what: HappeningResponse,
}

impl From<Activity> for ActivityResponse {
    fn from(entry: Activity) -> Self {
        Self {
            event_id: wire::id(entry.id),
            actor_id: wire::id(entry.actor.as_id()),
            occurred_at: wire::instant(entry.at),
            what: entry.what.into(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct ActivityPageResponse {
    entries: Vec<ActivityResponse>,
    /// The `after` of the next page, or `null` when no more follow.
    next: Option<String>,
}

/// `GET /organizations/{org}/projects/{project}/activity?after=&limit=`.
pub(crate) async fn list<P: InsightsPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    RawQuery(query): RawQuery,
) -> Result<([(HeaderName, String); 1], Json<ActivityPageResponse>), ApiError> {
    let (actor, organization, project) =
        wire::insights_place(&organization, &project, actor.account_id)?;
    let (after, limit) = page_asked(query.as_deref())?;
    let ports = &*state.ports;
    let page = ListProjectActivity::new(ports.project_log(), ports.insights_access())
        .execute(actor, organization, project, after, limit)
        .await?;
    Ok((
        [session::no_store()],
        Json(ActivityPageResponse {
            entries: page.entries.into_iter().map(Into::into).collect(),
            next: page.next.map(wire::id),
        }),
    ))
}
