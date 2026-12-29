//! How the tests of the activity write the events of the modules (E10-2):
//! the port only reads them. That the modules write them like this is
//! checked where they are decoded (`activity_row.rs`).

use ceiba_insights::domain::{
    AccountId, Activity, BoardMode, Change, Happening, IssueId, IssueRef, IssueType, ProjectId,
    Role, SprintId, SprintPlan, Status, StatusGroup, StatusId,
};
use serde_json::{Value, json};

fn id(account: AccountId) -> String {
    account.as_id().to_string()
}

fn role(role: Role) -> &'static str {
    match role {
        Role::Admin => "admin",
        Role::Member => "member",
        Role::ReadOnly => "read_only",
    }
}

fn group(group: StatusGroup) -> &'static str {
    match group {
        StatusGroup::ToDo => "to_do",
        StatusGroup::InProgress => "in_progress",
        StatusGroup::Done => "done",
    }
}

fn issue_type(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "epic",
        IssueType::Story => "story",
        IssueType::Task => "task",
        IssueType::Bug => "bug",
        IssueType::Subtask => "subtask",
    }
}

/// The kind and the payload of the row of `change_event` an entry has.
pub fn row_of(project: ProjectId, entry: &Activity) -> (&'static str, String) {
    let by = |field: &str, mut payload: Value| {
        payload[field] = json!(id(entry.actor));
        payload
    };
    let of = |issue: &IssueRef, mut payload: Value| {
        payload["issue_id"] = json!(issue.id.as_id().to_string());
        by("account_id", payload)
    };
    let named = |name: &String| by("account_id", json!({ "name": name }));
    let (kind, mut payload) = match &entry.what {
        Happening::IssueCreated {
            issue,
            issue_type: created,
            title,
        } => {
            let payload = json!({
                "number": issue.number,
                "type": issue_type(*created),
                "title": title,
            });
            ("IssueCreated", of(issue, payload))
        }
        Happening::IssueChanged {
            issue,
            field,
            old,
            new,
        } => {
            let payload = json!({ "field": field, "old_value": old, "new_value": new });
            ("IssueFieldChanged", of(issue, payload))
        }
        Happening::IssueMoved { issue, from, to } => {
            let payload = json!({ "from_status_name": from, "to_status_name": to });
            ("IssueTransitioned", of(issue, payload))
        }
        Happening::IssueCommented { issue } => ("CommentAdded", of(issue, json!({}))),
        Happening::FileAttached { issue, file_name } => (
            "AttachmentAdded",
            of(issue, json!({ "file_name": file_name })),
        ),
        Happening::FileRemoved { issue, file_name } => (
            "AttachmentRemoved",
            of(issue, json!({ "file_name": file_name })),
        ),
        Happening::IssueDeleted { issue, title } => (
            "IssueDeleted",
            of(issue, json!({ "number": issue.number, "title": title })),
        ),
        Happening::SprintCreated { name } => ("SprintCreated", named(name)),
        Happening::SprintEdited { name } => ("SprintEdited", named(name)),
        Happening::SprintStarted { name } => ("SprintStarted", named(name)),
        Happening::SprintClosed { name } => ("SprintClosed", named(name)),
        Happening::VersionCreated { name } => ("VersionCreated", named(name)),
        Happening::VersionEdited { name } => ("VersionEdited", named(name)),
        Happening::VersionReleased { name } => ("VersionReleased", named(name)),
        Happening::StatusAdded { name } => ("StatusAdded", named(name)),
        Happening::StatusRenamed { from, to } => (
            "StatusRenamed",
            by("account_id", json!({ "from": from, "to": to })),
        ),
        Happening::StatusRegrouped { name, group: to } => {
            let mut payload = named(name);
            payload["category"] = json!(group(*to));
            ("StatusCategoryChanged", payload)
        }
        Happening::StatusRemoved { name } => ("StatusRemoved", named(name)),
        Happening::BoardModeChanged { mode } => {
            let mode = match mode {
                BoardMode::Sprint => "sprint",
                BoardMode::Kanban => "kanban",
            };
            (
                "BoardModeChanged",
                by("account_id", json!({ "mode": mode })),
            )
        }
        Happening::ProjectCreated => ("ProjectCreated", by("account_id", json!({}))),
        Happening::ProjectEdited => ("ProjectEdited", by("edited_by", json!({}))),
        Happening::ProjectRulesChanged => ("ProjectRulesChanged", by("changed_by", json!({}))),
        Happening::MemberAdded { account, role: as_ } => (
            "MemberAdded",
            by(
                "added_by",
                json!({ "account_id": id(*account), "role": role(*as_) }),
            ),
        ),
        Happening::MemberRoleChanged { account, role: as_ } => (
            "MemberRoleChanged",
            by(
                "changed_by",
                json!({ "account_id": id(*account), "role": role(*as_) }),
            ),
        ),
        Happening::MemberRemoved { account } => (
            "MemberRemoved",
            by("removed_by", json!({ "account_id": id(*account) })),
        ),
    };
    payload["project_id"] = json!(project.as_id().to_string());
    (kind, payload.to_string())
}

/// The kind and the payload of the row of `change_event` a change the
/// reports count has (E10-1).
pub fn change_row_of(project: ProjectId, change: &Change) -> (&'static str, String) {
    let status_id = |id: &StatusId| json!(id.as_id().to_string());
    let sprint_id = |id: &SprintId| json!(id.as_id().to_string());
    let status = |status: &Status| {
        json!({
            "status_id": status_id(&status.id),
            "name": status.name,
            "category": group(status.group),
        })
    };
    let sprint = |id: &SprintId, plan: &SprintPlan| json!({ "sprint_id": sprint_id(id), "name": plan.name, "end_date": plan.end });
    let field = |issue: &IssueId, field: &str, new: Option<String>| json!({ "issue_id": issue.as_id().to_string(), "field": field, "new_value": new });
    let (kind, mut payload) = match change {
        Change::WorkflowCreated(statuses) => {
            let statuses: Vec<_> = statuses.iter().map(status).collect();
            ("WorkflowCreated", json!({ "statuses": statuses }))
        }
        Change::StatusAdded(added) => ("StatusAdded", status(added)),
        Change::StatusRenamed { status, name } => (
            "StatusRenamed",
            json!({ "status_id": status_id(status), "from": "Antes", "to": name }),
        ),
        Change::StatusRegrouped { status, group: to } => (
            "StatusCategoryChanged",
            json!({ "status_id": status_id(status), "name": "Uno", "category": group(*to) }),
        ),
        Change::StatusesReordered(order) => {
            let order: Vec<_> = order.iter().map(status_id).collect();
            ("StatusesReordered", json!({ "order": order }))
        }
        Change::StatusRemoved(status) => (
            "StatusRemoved",
            json!({ "status_id": status_id(status), "name": "Uno" }),
        ),
        Change::IssueCreated {
            issue,
            issue_type: created,
            status,
        } => (
            "IssueCreated",
            json!({
                "issue_id": issue.as_id().to_string(),
                "number": 1,
                "type": issue_type(*created),
                "status_id": status_id(status),
            }),
        ),
        Change::IssueMoved { issue, to } => (
            "IssueTransitioned",
            json!({ "issue_id": issue.as_id().to_string(), "to_status_id": status_id(to) }),
        ),
        Change::IssueEstimated { issue, points } => (
            "IssueFieldChanged",
            field(issue, "points", points.map(|points| points.to_string())),
        ),
        Change::IssuePlanned { issue, sprint } => {
            let sprint = sprint.map(|sprint| sprint.as_id().to_string());
            ("IssueFieldChanged", field(issue, "sprint", sprint))
        }
        Change::IssueAssigned { issue, assignee } => (
            "IssueFieldChanged",
            field(issue, "assignee", assignee.map(id)),
        ),
        Change::IssueDeleted(issue) => (
            "IssueDeleted",
            json!({ "issue_id": issue.as_id().to_string(), "number": 1 }),
        ),
        Change::SprintStarted { sprint: id, plan } => ("SprintStarted", sprint(id, plan)),
        Change::SprintEdited { sprint: id, plan } => ("SprintEdited", sprint(id, plan)),
        Change::SprintClosed(id) => ("SprintClosed", json!({ "sprint_id": sprint_id(id) })),
    };
    payload["project_id"] = json!(project.as_id().to_string());
    (kind, payload.to_string())
}

/// The events of a project that are no news for its activity (D96): what
/// happens to the order, to who watches, and what only the admins may see.
pub const LEFT_OUT: [&str; 14] = [
    "IssueRanked",
    "IssueWatched",
    "IssueUnwatched",
    "WorkflowCreated",
    "StatusesReordered",
    "BoardColumnsConfigured",
    "StatusRetiring",
    "StatusRetirementCancelled",
    "DefaultDoneStatusChanged",
    "ProjectCodeRegenerated",
    "FilterSaved",
    "GitHubRepositoryConnected",
    "GitHubRepositoryDisconnected",
    "ProjectPluginTurned",
];
