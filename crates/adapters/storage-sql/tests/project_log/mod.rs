//! How the tests of the activity write the events of the modules (E10-2):
//! the port only reads them. That the modules write them like this is
//! checked where they are decoded (`activity_row.rs`).

use ceiba_insights::domain::{
    AccountId, Activity, Happening, IssueRef, IssueType, ProjectId, Role, StatusGroup,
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
            issue_type,
            title,
        } => {
            let issue_type = match issue_type {
                IssueType::Epic => "epic",
                IssueType::Story => "story",
                IssueType::Task => "task",
                IssueType::Bug => "bug",
                IssueType::Subtask => "subtask",
            };
            let payload = json!({ "number": issue.number, "type": issue_type, "title": title });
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

/// The events of a project that are no news for its activity (D96): what
/// happens to the order, to who watches, and what only the admins may see.
pub const LEFT_OUT: [&str; 13] = [
    "IssueRanked",
    "IssueWatched",
    "IssueUnwatched",
    "WorkflowCreated",
    "StatusesReordered",
    "StatusRetiring",
    "StatusRetirementCancelled",
    "DefaultDoneStatusChanged",
    "ProjectCodeRegenerated",
    "FilterSaved",
    "GitHubRepositoryConnected",
    "GitHubRepositoryDisconnected",
    "ProjectPluginTurned",
];
