//! How a domain event is written to a row of `change_event`, shared by both
//! engines.

use ceiba_ai::domain::{AiConnected, AiDisconnected};
use ceiba_github::domain::{
    AccountId as GitHubAccountId, Repository, RepositoryConnected, RepositoryDisconnected,
    RepositoryId,
};
use ceiba_identity::domain::IdentityEvent;
use ceiba_issues::domain::{
    AccountId, AttachmentId, CommentId, IssueEvent, IssueField, IssueId, IssueKey, IssueNumber,
    IssueTitle, IssueType, OrganizationId, ProjectId, ProjectKey, Rank, StatusId,
};
use ceiba_kernel::{Id, Timestamp};
use ceiba_planning::domain::{SprintEvent, VersionEvent};
use ceiba_plugins::domain::{PluginDataErased, PluginsChosen, ProjectPluginTurned};
use ceiba_projects::domain::{ProjectDescription, ProjectEvent};
use ceiba_search::domain::FilterEvent;
use ceiba_workflow::domain::{Status, WorkflowEvent};
use serde_json::json;

use crate::error::issue_storage_error;
use crate::issue_row::type_to_text;
use crate::organization_row::role_to_text as organization_role_to_text;
use crate::project_row::{role_to_text, template_to_text};
use crate::workflow_row::{board_mode_to_text, category_to_text, workflow_template_to_text};

/// The values of one row of `change_event`.
pub(crate) struct EventRow {
    pub id: String,
    pub kind: &'static str,
    /// JSON text.
    pub payload: String,
    pub occurred_at: Timestamp,
}

pub(crate) fn event_row(event: &IdentityEvent) -> EventRow {
    let payload = match event {
        IdentityEvent::AccountRegistered {
            account_id,
            username,
            // In their own columns.
            event_id: _,
            occurred_at: _,
        } => json!({
            "account_id": account_id.as_id().to_string(),
            "username": username.as_str(),
        }),
        IdentityEvent::AccountDeactivated {
            account_id,
            organization_ids,
            event_id: _,
            occurred_at: _,
        }
        | IdentityEvent::AccountReactivated {
            account_id,
            organization_ids,
            event_id: _,
            occurred_at: _,
        } => json!({
            "account_id": account_id.as_id().to_string(),
            "organization_ids": organization_ids
                .iter()
                .map(|id| id.as_id().to_string())
                .collect::<Vec<_>>(),
        }),
        // Never the team code.
        IdentityEvent::OrganizationFounded {
            organization_id,
            name,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "name": name.as_str(),
            "account_id": account_id.as_id().to_string(),
        }),
        // Never the team code, neither the old nor the new one.
        IdentityEvent::TeamCodeRegenerated {
            organization_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        IdentityEvent::OrganizationRenamed {
            organization_id,
            previous_name,
            name,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "previous_name": previous_name.as_str(),
            "name": name.as_str(),
            "account_id": account_id.as_id().to_string(),
        }),
        IdentityEvent::MemberJoinedOrganization {
            organization_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        IdentityEvent::MemberLeft {
            organization_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        IdentityEvent::MemberExpelled {
            organization_id,
            account_id,
            expelled_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "expelled_by": expelled_by.as_id().to_string(),
        }),
        IdentityEvent::MemberReadmitted {
            organization_id,
            account_id,
            readmitted_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "readmitted_by": readmitted_by.as_id().to_string(),
        }),
        IdentityEvent::OrganizationRoleChanged {
            organization_id,
            account_id,
            role,
            changed_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "role": organization_role_to_text(*role),
            "changed_by": changed_by.as_id().to_string(),
        }),
        IdentityEvent::OwnershipTransferOffered {
            transfer_id,
            organization_id,
            account_id,
            offered_by,
            expires_at,
            event_id: _,
            occurred_at: _,
        } => json!({
            "transfer_id": transfer_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "offered_by": offered_by.as_id().to_string(),
            "expires_at": expires_at.to_string(),
        }),
        IdentityEvent::OwnershipTransferCancelled {
            transfer_id,
            organization_id,
            account_id,
            cancelled_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "transfer_id": transfer_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "cancelled_by": cancelled_by.as_id().to_string(),
        }),
        IdentityEvent::OwnershipTransferRejected {
            transfer_id,
            organization_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "transfer_id": transfer_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        IdentityEvent::OwnershipTransferred {
            transfer_id,
            organization_id,
            account_id,
            previous_owner,
            event_id: _,
            occurred_at: _,
        } => json!({
            "transfer_id": transfer_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "previous_owner": previous_owner.as_id().to_string(),
        }),
        // Never the password nor its hash.
        IdentityEvent::PasswordChanged {
            account_id,
            session_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "account_id": account_id.as_id().to_string(),
            "session_id": session_id.as_id().to_string(),
        }),
        // Never the code nor its hash.
        IdentityEvent::PasswordResetIssued {
            reset_id,
            organization_id,
            account_id,
            issued_by,
            expires_at,
            event_id: _,
            occurred_at: _,
        } => json!({
            "reset_id": reset_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "issued_by": issued_by.as_id().to_string(),
            "expires_at": expires_at.to_string(),
        }),
        // Never the password nor its hash.
        IdentityEvent::PasswordResetCompleted {
            reset_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "reset_id": reset_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        IdentityEvent::SessionStarted {
            session_id,
            account_id,
            expires_at,
            event_id: _,
            occurred_at: _,
        }
        | IdentityEvent::SessionRenewed {
            session_id,
            account_id,
            expires_at,
            event_id: _,
            occurred_at: _,
        } => json!({
            "session_id": session_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "expires_at": expires_at.to_string(),
        }),
        IdentityEvent::SessionRevoked {
            session_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "session_id": session_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        // Never the token nor its hash.
        IdentityEvent::AccessTokenCreated {
            token_id,
            account_id,
            organization_id,
            access,
            expires_at,
            event_id: _,
            occurred_at: _,
        } => json!({
            "token_id": token_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "access": access.id(),
            "expires_at": expires_at.to_string(),
        }),
        IdentityEvent::AccessTokenRevoked {
            token_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "token_id": token_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        // Never the device's mark nor its hash.
        IdentityEvent::KnownDeviceAdded {
            device_id,
            account_id,
            event_id: _,
            occurred_at: _,
        }
        | IdentityEvent::KnownDeviceForgotten {
            device_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "device_id": device_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
    };
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}

pub(crate) fn project_event_row(event: &ProjectEvent) -> EventRow {
    let payload = match event {
        ProjectEvent::ProjectCreated {
            project_id,
            organization_id,
            key,
            name,
            template,
            language,
            account_id,
            // In their own columns.
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "key": key.as_str(),
            "name": name.as_str(),
            "template": template_to_text(*template),
            "language": language.as_tag(),
            "account_id": account_id.as_id().to_string(),
        }),
        ProjectEvent::MemberAdded {
            project_id,
            account_id,
            role,
            added_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "role": role_to_text(*role),
            "added_by": added_by.as_id().to_string(),
        }),
        ProjectEvent::MemberRoleChanged {
            project_id,
            account_id,
            role,
            changed_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "role": role_to_text(*role),
            "changed_by": changed_by.as_id().to_string(),
        }),
        ProjectEvent::MemberRemoved {
            project_id,
            account_id,
            removed_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
            "removed_by": removed_by.as_id().to_string(),
        }),
        // Never the code, old or new.
        ProjectEvent::ProjectCodeRegenerated {
            project_id,
            regenerated_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "regenerated_by": regenerated_by.as_id().to_string(),
        }),
        ProjectEvent::ProjectEdited {
            project_id,
            previous_key,
            key,
            name,
            description,
            edited_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "previous_key": previous_key.as_str(),
            "key": key.as_str(),
            "name": name.as_str(),
            "description": description.as_ref().map(ProjectDescription::as_str),
            "edited_by": edited_by.as_id().to_string(),
        }),
        ProjectEvent::ProjectRulesChanged {
            project_id,
            rules,
            changed_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "parallel_sprints": rules.parallel_sprints,
            "delete_with_subtasks": rules.delete_with_subtasks,
            "release_with_open_issues": rules.release_with_open_issues,
            "changed_by": changed_by.as_id().to_string(),
        }),
        ProjectEvent::ProjectDeleted {
            project_id,
            organization_id,
            key,
            name,
            deleted_by,
            event_id: _,
            occurred_at: _,
        } => json!({
            "project_id": project_id.as_id().to_string(),
            "organization_id": organization_id.as_id().to_string(),
            "key": key.as_str(),
            "name": name.as_str(),
            "deleted_by": deleted_by.as_id().to_string(),
        }),
    };
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}

fn status_json(status: &Status) -> serde_json::Value {
    json!({
        "status_id": status.id().as_id().to_string(),
        "name": status.name().as_str(),
        "category": category_to_text(status.category()),
    })
}

/// Every workflow event carries its project and its actor; the rest
/// depends on the event (D37).
pub(crate) fn workflow_event_row(event: &WorkflowEvent) -> EventRow {
    let details = match event {
        WorkflowEvent::WorkflowCreated {
            template,
            statuses,
            default_done,
            ..
        } => json!({
            "template": workflow_template_to_text(*template),
            "statuses": statuses.iter().map(status_json).collect::<Vec<_>>(),
            "default_done": default_done.as_id().to_string(),
        }),
        WorkflowEvent::StatusAdded {
            status_id,
            name,
            category,
            ..
        }
        | WorkflowEvent::StatusCategoryChanged {
            status_id,
            name,
            category,
            ..
        } => json!({
            "status_id": status_id.as_id().to_string(),
            "name": name.as_str(),
            "category": category_to_text(*category),
        }),
        WorkflowEvent::StatusRenamed {
            status_id,
            from,
            to,
            ..
        } => json!({
            "status_id": status_id.as_id().to_string(),
            "from": from.as_str(),
            "to": to.as_str(),
        }),
        WorkflowEvent::StatusesReordered { order, .. } => json!({
            "order": order.iter().map(|id| id.as_id().to_string()).collect::<Vec<_>>(),
        }),
        WorkflowEvent::BoardModeChanged { mode, .. } => json!({
            "mode": board_mode_to_text(*mode),
        }),
        WorkflowEvent::BoardColumnsConfigured { columns, .. } => json!({
            "columns": columns
                .iter()
                .map(|column| json!({
                    "name": column.name.as_ref().map(|name| name.as_str()),
                    "wip_limit": column.wip_limit.map(|limit| limit.get()),
                    "statuses": column
                        .statuses
                        .iter()
                        .map(|id| id.as_id().to_string())
                        .collect::<Vec<_>>(),
                }))
                .collect::<Vec<_>>(),
        }),
        WorkflowEvent::StatusRetiring {
            status_id,
            name,
            mark,
            ..
        } => json!({
            "status_id": status_id.as_id().to_string(),
            "name": name.as_str(),
            "mark": mark.revision(),
        }),
        WorkflowEvent::StatusRemoved {
            status_id, name, ..
        }
        | WorkflowEvent::StatusRetirementCancelled {
            status_id, name, ..
        }
        | WorkflowEvent::DefaultDoneStatusChanged {
            status_id, name, ..
        } => json!({
            "status_id": status_id.as_id().to_string(),
            "name": name.as_str(),
        }),
    };
    let mut payload = json!({
        "project_id": event.project_id().as_id().to_string(),
        "account_id": event.actor().as_id().to_string(),
    });
    if let (Some(payload), serde_json::Value::Object(details)) = (payload.as_object_mut(), details)
    {
        payload.extend(details);
    }
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}

pub(crate) fn issue_event_row(event: &IssueEvent) -> EventRow {
    let payload = match event {
        // Never the description (D40): whoever needs it reads the issue.
        IssueEvent::IssueCreated {
            organization_id,
            project_id,
            issue_id,
            number,
            key,
            issue_type,
            title,
            status_id,
            status_name,
            parent_id,
            account_id,
            // In their own columns.
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "number": number.get(),
            "key": key.to_string(),
            "type": type_to_text(*issue_type),
            "title": title.as_str(),
            "status_id": status_id.as_id().to_string(),
            "status_name": status_name,
            "parent_id": parent_id.map(|parent| parent.as_id().to_string()),
            "account_id": account_id.as_id().to_string(),
        }),
        // Only the changed field and its two values (E4-2).
        IssueEvent::IssueFieldChanged {
            organization_id,
            project_id,
            issue_id,
            revision,
            field,
            old_value,
            new_value,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "revision": revision,
            "field": field.as_str(),
            "old_value": old_value,
            "new_value": new_value,
            "account_id": account_id.as_id().to_string(),
        }),
        // Only its identifier: the body stays out of the history (D49).
        IssueEvent::CommentAdded {
            organization_id,
            project_id,
            issue_id,
            comment_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "comment_id": comment_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        IssueEvent::AttachmentAdded {
            organization_id,
            project_id,
            issue_id,
            attachment_id,
            file_name,
            account_id,
            event_id: _,
            occurred_at: _,
        }
        | IssueEvent::AttachmentRemoved {
            organization_id,
            project_id,
            issue_id,
            attachment_id,
            file_name,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "attachment_id": attachment_id.as_id().to_string(),
            "file_name": file_name,
            "account_id": account_id.as_id().to_string(),
        }),
        // Watching is a personal preference, identified without issue data.
        IssueEvent::IssueWatched {
            organization_id,
            project_id,
            issue_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        IssueEvent::IssueUnwatched {
            organization_id,
            project_id,
            issue_id,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        // Its number and title, so the history can name it (D48).
        IssueEvent::IssueDeleted {
            organization_id,
            project_id,
            issue_id,
            number,
            title,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "number": number.get(),
            "title": title.as_str(),
            "account_id": account_id.as_id().to_string(),
        }),
        // Both statuses, with the names they had then (D47).
        IssueEvent::IssueTransitioned {
            organization_id,
            project_id,
            issue_id,
            revision,
            from_status_id,
            from_status_name,
            to_status_id,
            to_status_name,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "revision": revision,
            "from_status_id": from_status_id.as_id().to_string(),
            "from_status_name": from_status_name,
            "to_status_id": to_status_id.as_id().to_string(),
            "to_status_name": to_status_name,
            "account_id": account_id.as_id().to_string(),
        }),
        // The rank it was placed at, so the order it had is recoverable
        // (E5-4, D54). It is not a history entry.
        IssueEvent::IssueRanked {
            organization_id,
            project_id,
            issue_id,
            rank,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "issue_id": issue_id.as_id().to_string(),
            "rank": rank.as_str(),
            "account_id": account_id.as_id().to_string(),
        }),
    };
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}

fn github_payload(repository: &Repository, id: RepositoryId, account: GitHubAccountId) -> String {
    json!({
        "organization_id": repository.organization_id.as_id().to_string(),
        "project_id": repository.project_id.as_id().to_string(),
        "repository_id": id.as_id().to_string(),
        "name": repository.name.to_string(),
        "account_id": account.as_id().to_string(),
    })
    .to_string()
}

/// Never the token, not even sealed. `id` is the one it is stored with.
pub(crate) fn github_connected_event_row(
    event: &RepositoryConnected,
    id: RepositoryId,
) -> EventRow {
    EventRow {
        id: event.event_id.to_string(),
        kind: RepositoryConnected::NAME,
        payload: github_payload(&event.repository, id, event.account_id),
        occurred_at: event.occurred_at,
    }
}

pub(crate) fn github_disconnected_event_row(event: &RepositoryDisconnected) -> EventRow {
    EventRow {
        id: event.event_id.to_string(),
        kind: RepositoryDisconnected::NAME,
        payload: github_payload(&event.repository, event.repository.id, event.account_id),
        occurred_at: event.occurred_at,
    }
}

/// Never the key, not even sealed.
pub(crate) fn ai_connected_event_row(event: &AiConnected) -> EventRow {
    let connection = &event.connection;
    let payload = json!({
        "organization_id": connection.organization_id.as_id().to_string(),
        "provider": connection.model.provider.id(),
        "model": connection.model.tier.id(),
        "account_id": connection.connected_by.as_id().to_string(),
    });
    EventRow {
        id: event.event_id.to_string(),
        kind: AiConnected::NAME,
        payload: payload.to_string(),
        occurred_at: connection.connected_at,
    }
}

pub(crate) fn ai_disconnected_event_row(event: &AiDisconnected) -> EventRow {
    let payload = json!({
        "organization_id": event.organization_id.as_id().to_string(),
        "account_id": event.account_id.as_id().to_string(),
    });
    EventRow {
        id: event.event_id.to_string(),
        kind: AiDisconnected::NAME,
        payload: payload.to_string(),
        occurred_at: event.occurred_at,
    }
}

pub(crate) fn plugins_event_row(event: &PluginsChosen) -> EventRow {
    let plugins: Vec<_> = event
        .selection
        .plugins()
        .map(|plugin| plugin.id())
        .collect();
    let payload = json!({
        "organization_id": event.organization_id.as_id().to_string(),
        "use": event.selection.workspace_use().id(),
        "plugins": plugins,
        "account_id": event.account_id.as_id().to_string(),
    });
    EventRow {
        id: event.event_id.to_string(),
        kind: PluginsChosen::NAME,
        payload: payload.to_string(),
        occurred_at: event.occurred_at,
    }
}

pub(crate) fn plugin_data_event_row(event: &PluginDataErased) -> EventRow {
    let payload = json!({
        "organization_id": event.organization_id.as_id().to_string(),
        "plugin": event.plugin.id(),
        "account_id": event.account_id.as_id().to_string(),
    });
    EventRow {
        id: event.event_id.to_string(),
        kind: PluginDataErased::NAME,
        payload: payload.to_string(),
        occurred_at: event.occurred_at,
    }
}

pub(crate) fn project_plugin_event_row(event: &ProjectPluginTurned) -> EventRow {
    let payload = json!({
        "organization_id": event.organization_id.as_id().to_string(),
        "project_id": event.project_id.as_id().to_string(),
        "plugin": event.plugin.id(),
        "on": event.on,
        "account_id": event.account_id.as_id().to_string(),
    });
    EventRow {
        id: event.event_id.to_string(),
        kind: ProjectPluginTurned::NAME,
        payload: payload.to_string(),
        occurred_at: event.occurred_at,
    }
}

/// A sprint's goal stays in its row, not in the event history (E6-1).
pub(crate) fn sprint_event_row(event: &SprintEvent) -> EventRow {
    let payload = match event {
        SprintEvent::SprintCreated {
            organization_id,
            project_id,
            sprint_id,
            name,
            start_date,
            end_date,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "sprint_id": sprint_id.as_id().to_string(),
            "name": name.as_str(),
            "start_date": start_date.map(|date| date.to_string()),
            "end_date": end_date.map(|date| date.to_string()),
            "account_id": account_id.as_id().to_string(),
        }),
        SprintEvent::SprintEdited {
            organization_id,
            project_id,
            sprint_id,
            revision,
            name,
            start_date,
            end_date,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "sprint_id": sprint_id.as_id().to_string(),
            "revision": revision,
            "name": name.as_str(),
            "start_date": start_date.map(|date| date.to_string()),
            "end_date": end_date.map(|date| date.to_string()),
            "account_id": account_id.as_id().to_string(),
        }),
        SprintEvent::SprintStarted {
            organization_id,
            project_id,
            sprint_id,
            revision,
            name,
            start_date,
            end_date,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "sprint_id": sprint_id.as_id().to_string(),
            "revision": revision,
            "name": name.as_str(),
            "start_date": start_date.to_string(),
            "end_date": end_date.to_string(),
            "account_id": account_id.as_id().to_string(),
        }),
        // Where its unfinished issues go (E6-3, D56): the reaction of issues
        // reads it back.
        SprintEvent::SprintClosed {
            organization_id,
            project_id,
            sprint_id,
            revision,
            name,
            move_to,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "sprint_id": sprint_id.as_id().to_string(),
            "revision": revision,
            "name": name.as_str(),
            "move_to": move_to.map(|sprint| sprint.as_id().to_string()),
            "account_id": account_id.as_id().to_string(),
        }),
    };
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: match event {
            SprintEvent::SprintCreated { occurred_at, .. }
            | SprintEvent::SprintEdited { occurred_at, .. }
            | SprintEvent::SprintStarted { occurred_at, .. }
            | SprintEvent::SprintClosed { occurred_at, .. } => *occurred_at,
        },
    }
}

/// A version's description stays in its row, not in the event history (E7-1).
pub(crate) fn version_event_row(event: &VersionEvent) -> EventRow {
    let payload = match event {
        VersionEvent::VersionCreated {
            organization_id,
            project_id,
            version_id,
            name,
            release_date,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "version_id": version_id.as_id().to_string(),
            "name": name.as_str(),
            "release_date": release_date.map(|date| date.to_string()),
            "account_id": account_id.as_id().to_string(),
        }),
        VersionEvent::VersionEdited {
            organization_id,
            project_id,
            version_id,
            revision,
            name,
            release_date,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "version_id": version_id.as_id().to_string(),
            "revision": revision,
            "name": name.as_str(),
            "release_date": release_date.map(|date| date.to_string()),
            "account_id": account_id.as_id().to_string(),
        }),
        // Where its open issues go (D84): the reaction of issues reads it
        // back.
        VersionEvent::VersionReleased {
            organization_id,
            project_id,
            version_id,
            revision,
            name,
            move_to,
            account_id,
            event_id: _,
            occurred_at: _,
        } => json!({
            "organization_id": organization_id.as_id().to_string(),
            "project_id": project_id.as_id().to_string(),
            "version_id": version_id.as_id().to_string(),
            "revision": revision,
            "name": name.as_str(),
            "move_to": move_to.map(|version| version.as_id().to_string()),
            "account_id": account_id.as_id().to_string(),
        }),
    };
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}

/// A filter's name and query stay in its row, never in the event history: a
/// private filter is private (E8-2).
pub(crate) fn filter_event_row(event: &FilterEvent) -> EventRow {
    let (organization_id, project_id, filter_id, revision, shared, account_id) = match event {
        FilterEvent::FilterSaved {
            organization_id,
            project_id,
            filter_id,
            revision,
            shared,
            account_id,
            event_id: _,
            occurred_at: _,
        }
        | FilterEvent::FilterEdited {
            organization_id,
            project_id,
            filter_id,
            revision,
            shared,
            account_id,
            event_id: _,
            occurred_at: _,
        } => (
            organization_id,
            project_id,
            filter_id,
            Some(revision),
            shared,
            account_id,
        ),
        FilterEvent::FilterDeleted {
            organization_id,
            project_id,
            filter_id,
            shared,
            account_id,
            event_id: _,
            occurred_at: _,
        } => (
            organization_id,
            project_id,
            filter_id,
            None,
            shared,
            account_id,
        ),
    };
    let mut payload = json!({
        "organization_id": organization_id.as_id().to_string(),
        "project_id": project_id.as_id().to_string(),
        "filter_id": filter_id.as_id().to_string(),
        "shared": shared,
        "account_id": account_id.as_id().to_string(),
    });
    if let Some(revision) = revision {
        payload["revision"] = json!(revision);
    }
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}

/// Decodes the issue events that someone reads: those of the history (D50)
/// and `IssueDeleted`, for the notifications (E9-1).
pub(crate) fn decode_issue_event(
    kind: &str,
    event_id: &str,
    payload: &str,
    occurred_at: Timestamp,
) -> Result<IssueEvent, ceiba_issues::application::ports::StorageError> {
    let payload: serde_json::Value = serde_json::from_str(payload).map_err(|error| {
        issue_storage_error(format!("stored issue event payload is invalid: {error}"))
    })?;
    let string = |field: &str| -> Result<&str, ceiba_issues::application::ports::StorageError> {
        payload
            .get(field)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                issue_storage_error(format!("stored issue event field {field:?} is not text"))
            })
    };
    let optional_string =
        |field: &str| -> Result<Option<String>, ceiba_issues::application::ports::StorageError> {
            match payload.get(field) {
                Some(serde_json::Value::Null) => Ok(None),
                Some(serde_json::Value::String(value)) => Ok(Some(value.clone())),
                _ => Err(issue_storage_error(format!(
                    "stored issue event field {field:?} is not optional text"
                ))),
            }
        };
    let id =
        |text: &str, what: &str| -> Result<Id, ceiba_issues::application::ports::StorageError> {
            text.parse()
                .map_err(|_| issue_storage_error(format!("stored {what} {text:?} is not a UUID")))
        };
    let number = || {
        payload
            .get("number")
            .and_then(serde_json::Value::as_u64)
            .and_then(|number| u32::try_from(number).ok())
            .and_then(IssueNumber::new)
            .ok_or_else(|| issue_storage_error("stored issue event number is invalid"))
    };
    let event_id = id(event_id, "issue event id")?;
    let organization_id = OrganizationId::new(id(string("organization_id")?, "organization id")?);
    let project_id = ProjectId::new(id(string("project_id")?, "project id")?);
    let issue_id = IssueId::new(id(string("issue_id")?, "issue id")?);
    let account_id = AccountId::new(id(string("account_id")?, "account id")?);

    match kind {
        "IssueCreated" => {
            let number = number()?;
            let key = string("key")?;
            let (project_key, key_number) = key.rsplit_once('-').ok_or_else(|| {
                issue_storage_error(format!("stored issue event key {key:?} is invalid"))
            })?;
            if key_number.parse::<u32>().ok() != Some(number.get()) {
                return Err(issue_storage_error(format!(
                    "stored issue event key {key:?} does not match its number"
                )));
            }
            let issue_type = match string("type")? {
                "epic" => IssueType::Epic,
                "story" => IssueType::Story,
                "task" => IssueType::Task,
                "bug" => IssueType::Bug,
                "subtask" => IssueType::Subtask,
                other => {
                    return Err(issue_storage_error(format!(
                        "stored issue type {other:?} is not known"
                    )));
                }
            };
            let title_text = string("title")?;
            let title = IssueTitle::new(title_text).map_err(|violation| {
                issue_storage_error(format!(
                    "stored issue event title {title_text:?} is invalid: {violation:?}"
                ))
            })?;
            let parent_id = match payload.get("parent_id") {
                Some(serde_json::Value::Null) => None,
                Some(serde_json::Value::String(value)) => {
                    Some(IssueId::new(id(value, "parent issue id")?))
                }
                _ => return Err(issue_storage_error("stored parent issue id is invalid")),
            };
            Ok(IssueEvent::IssueCreated {
                event_id,
                organization_id,
                project_id,
                issue_id,
                number,
                key: IssueKey::new(ProjectKey::new(project_key), number),
                issue_type,
                title,
                status_id: StatusId::new(id(string("status_id")?, "status id")?),
                status_name: string("status_name")?.to_owned(),
                parent_id,
                account_id,
                occurred_at,
            })
        }
        "IssueFieldChanged" => {
            let field = match string("field")? {
                "title" => IssueField::Title,
                "description" => IssueField::Description,
                "assignee" => IssueField::Assignee,
                "priority" => IssueField::Priority,
                "points" => IssueField::Points,
                "parent" => IssueField::Parent,
                "labels" => IssueField::Labels,
                "start_date" => IssueField::StartDate,
                "due_date" => IssueField::DueDate,
                "sprint" => IssueField::Sprint,
                "version" => IssueField::Version,
                "blocked_by" => IssueField::BlockedBy,
                other => {
                    return Err(issue_storage_error(format!(
                        "stored issue field {other:?} is not known"
                    )));
                }
            };
            let revision = payload
                .get("revision")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| issue_storage_error("stored issue event revision is invalid"))?;
            // A field that keeps no values never shows them, even if an
            // older row stored them (D45).
            let (old_value, new_value) = if field.keeps_values() {
                (optional_string("old_value")?, optional_string("new_value")?)
            } else {
                (None, None)
            };
            Ok(IssueEvent::IssueFieldChanged {
                event_id,
                organization_id,
                project_id,
                issue_id,
                revision,
                field,
                old_value,
                new_value,
                account_id,
                occurred_at,
            })
        }
        "IssueTransitioned" => {
            let revision = payload
                .get("revision")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| issue_storage_error("stored issue event revision is invalid"))?;
            Ok(IssueEvent::IssueTransitioned {
                event_id,
                organization_id,
                project_id,
                issue_id,
                revision,
                from_status_id: StatusId::new(id(string("from_status_id")?, "source status id")?),
                from_status_name: string("from_status_name")?.to_owned(),
                to_status_id: StatusId::new(id(string("to_status_id")?, "destination status id")?),
                to_status_name: string("to_status_name")?.to_owned(),
                account_id,
                occurred_at,
            })
        }
        "IssueRanked" => {
            let rank_text = string("rank")?;
            let rank = Rank::parse(rank_text).map_err(|violation| {
                issue_storage_error(format!(
                    "stored issue event rank {rank_text:?} is invalid: {violation:?}"
                ))
            })?;
            Ok(IssueEvent::IssueRanked {
                event_id,
                organization_id,
                project_id,
                issue_id,
                rank,
                account_id,
                occurred_at,
            })
        }
        "CommentAdded" => Ok(IssueEvent::CommentAdded {
            event_id,
            organization_id,
            project_id,
            issue_id,
            comment_id: CommentId::new(id(string("comment_id")?, "comment id")?),
            account_id,
            occurred_at,
        }),
        "AttachmentAdded" => Ok(IssueEvent::AttachmentAdded {
            event_id,
            organization_id,
            project_id,
            issue_id,
            attachment_id: AttachmentId::new(id(string("attachment_id")?, "attachment id")?),
            file_name: string("file_name")?.to_owned(),
            account_id,
            occurred_at,
        }),
        "AttachmentRemoved" => Ok(IssueEvent::AttachmentRemoved {
            event_id,
            organization_id,
            project_id,
            issue_id,
            attachment_id: AttachmentId::new(id(string("attachment_id")?, "attachment id")?),
            file_name: string("file_name")?.to_owned(),
            account_id,
            occurred_at,
        }),
        "IssueDeleted" => {
            let title = string("title")?;
            Ok(IssueEvent::IssueDeleted {
                event_id,
                organization_id,
                project_id,
                issue_id,
                number: number()?,
                title: IssueTitle::new(title).map_err(|violation| {
                    issue_storage_error(format!(
                        "stored issue event title {title:?} is invalid: {violation:?}"
                    ))
                })?,
                account_id,
                occurred_at,
            })
        }
        other => Err(issue_storage_error(format!(
            "stored issue event kind {other:?} is not read"
        ))),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_identity::domain::{
        AccountId, KnownDevice, KnownDeviceId, OrganizationId, OrganizationName, SessionTokenHash,
    };
    use ceiba_kernel::Id;

    use super::*;

    #[test]
    fn a_renaming_keeps_both_names_and_who_did_it() {
        let now = Timestamp::parse_rfc3339("2027-01-02T15:00:00.123Z").unwrap();
        let organization_id = OrganizationId::new(Id::new_v7(now));
        let account_id = AccountId::new(Id::new_v7(now));
        let row = event_row(&IdentityEvent::OrganizationRenamed {
            event_id: Id::new_v7(now),
            organization_id,
            previous_name: OrganizationName::new("Taller").unwrap(),
            name: OrganizationName::new("Taller Norte").unwrap(),
            account_id,
            occurred_at: now,
        });
        assert_eq!(row.kind, "OrganizationRenamed");
        let payload: serde_json::Value = serde_json::from_str(&row.payload).unwrap();
        assert_eq!(
            payload,
            json!({
                "organization_id": organization_id.as_id().to_string(),
                "previous_name": "Taller",
                "name": "Taller Norte",
                "account_id": account_id.as_id().to_string(),
            })
        );
    }

    #[test]
    fn a_known_device_event_names_the_device_and_the_account_never_its_mark() {
        let now = Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap();
        let device_id = KnownDeviceId::new(Id::new_v7(now));
        let account_id = AccountId::new(Id::new_v7(now));
        let (device, added) = KnownDevice::add(
            device_id,
            Id::new_v7(now),
            account_id,
            SessionTokenHash::new("secret-hash"),
            now,
        );
        let forgotten = device.forget(Id::new_v7(now), now);
        for (event, kind) in [
            (added, "KnownDeviceAdded"),
            (forgotten, "KnownDeviceForgotten"),
        ] {
            let row = event_row(&event);
            assert_eq!(row.id, event.id().to_string());
            assert_eq!(row.kind, kind);
            assert_eq!(row.occurred_at, now);
            let payload: serde_json::Value = serde_json::from_str(&row.payload).unwrap();
            assert_eq!(
                payload,
                json!({
                    "device_id": device_id.as_id().to_string(),
                    "account_id": account_id.as_id().to_string(),
                })
            );
            assert!(!row.payload.contains("secret-hash"));
        }
    }

    mod issue_history {
        #![allow(clippy::unwrap_used)]

        use ceiba_issues::domain::{
            AccountId, AttachmentId, CommentId, IssueEvent, IssueField, IssueId, IssueKey,
            IssueNumber, IssueTitle, IssueType, OrganizationId, ProjectId, ProjectKey, Rank,
            StatusId,
        };
        use ceiba_kernel::{Id, Timestamp};

        use super::super::{decode_issue_event, issue_event_row};

        fn now() -> Timestamp {
            Timestamp::parse_rfc3339("2026-11-24T15:00:00.123Z").unwrap()
        }

        fn new_id() -> Id {
            Id::new_v7(now())
        }

        fn round_trip(event: IssueEvent) -> IssueEvent {
            let row = issue_event_row(&event);
            decode_issue_event(row.kind, &row.id, &row.payload, row.occurred_at).unwrap()
        }

        fn field_changed(field: IssueField, old: Option<&str>, new: Option<&str>) -> IssueEvent {
            IssueEvent::IssueFieldChanged {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                revision: 3,
                field,
                old_value: old.map(str::to_owned),
                new_value: new.map(str::to_owned),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            }
        }

        #[test]
        fn a_creation_survives_the_row_with_and_without_parent() {
            for parent_id in [None, Some(IssueId::new(new_id()))] {
                let number = IssueNumber::new(12).unwrap();
                let event = IssueEvent::IssueCreated {
                    event_id: new_id(),
                    organization_id: OrganizationId::new(new_id()),
                    project_id: ProjectId::new(new_id()),
                    issue_id: IssueId::new(new_id()),
                    number,
                    key: IssueKey::new(ProjectKey::new("APP"), number),
                    issue_type: IssueType::Subtask,
                    title: IssueTitle::new("Publicar la aplicación").unwrap(),
                    status_id: StatusId::new(new_id()),
                    status_name: "Por hacer".to_owned(),
                    parent_id,
                    account_id: AccountId::new(new_id()),
                    occurred_at: now(),
                };
                assert_eq!(round_trip(event.clone()), event);
            }
        }

        #[test]
        fn every_field_change_survives_the_row() {
            let parent = new_id().to_string();
            let assignee = new_id().to_string();
            for event in [
                field_changed(IssueField::Title, Some("Antes"), Some("Después")),
                field_changed(IssueField::Assignee, None, Some(&assignee)),
                field_changed(IssueField::Priority, None, Some("high")),
                field_changed(IssueField::Points, Some("3"), None),
                field_changed(IssueField::Parent, Some(&parent), None),
                field_changed(IssueField::Labels, Some("api,web"), Some("web")),
                field_changed(IssueField::StartDate, None, Some("2026-12-01")),
                field_changed(IssueField::DueDate, Some("2026-12-31"), None),
                field_changed(IssueField::Description, None, None),
            ] {
                assert_eq!(round_trip(event.clone()), event);
            }
        }

        #[test]
        fn a_description_text_stored_by_an_older_release_is_never_decoded() {
            let stored = field_changed(IssueField::Description, Some("privado"), Some("secreto"));
            let IssueEvent::IssueFieldChanged {
                old_value,
                new_value,
                ..
            } = round_trip(stored)
            else {
                panic!("a field change decodes as a field change");
            };
            assert_eq!((old_value, new_value), (None, None));
        }

        #[test]
        fn a_transition_and_a_comment_survive_the_row() {
            let transition = IssueEvent::IssueTransitioned {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                revision: 2,
                from_status_id: StatusId::new(new_id()),
                from_status_name: "Por hacer".to_owned(),
                to_status_id: StatusId::new(new_id()),
                to_status_name: "En curso".to_owned(),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            };
            let comment = IssueEvent::CommentAdded {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                comment_id: CommentId::new(new_id()),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            };
            let attached = IssueEvent::AttachmentAdded {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                attachment_id: AttachmentId::new(new_id()),
                file_name: "más \"notas\" 🌱.txt".to_owned(),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            };
            let removed = IssueEvent::AttachmentRemoved {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                attachment_id: AttachmentId::new(new_id()),
                file_name: "a.txt".to_owned(),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            };
            for event in [transition, comment, attached, removed] {
                assert_eq!(round_trip(event.clone()), event);
            }
        }

        #[test]
        fn a_rank_change_survives_the_row() {
            let event = IssueEvent::IssueRanked {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                rank: Rank::parse("a5").unwrap(),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            };
            assert_eq!(round_trip(event.clone()), event);
        }

        #[test]
        fn a_deletion_is_decoded_for_the_notifications() {
            let event = IssueEvent::IssueDeleted {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                number: IssueNumber::FIRST,
                title: IssueTitle::new("Pagar").unwrap(),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            };
            assert_eq!(round_trip(event.clone()), event);
        }

        #[test]
        fn a_kind_nobody_reads_is_not_decoded() {
            let event = IssueEvent::IssueWatched {
                event_id: new_id(),
                organization_id: OrganizationId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                issue_id: IssueId::new(new_id()),
                account_id: AccountId::new(new_id()),
                occurred_at: now(),
            };
            let row = issue_event_row(&event);
            assert!(decode_issue_event(row.kind, &row.id, &row.payload, row.occurred_at).is_err());
        }
    }
}

#[cfg(test)]
mod sprint_history {
    #![allow(clippy::unwrap_used)]

    use ceiba_kernel::{Id, Timestamp};
    use ceiba_planning::domain::{
        AccountId, OrganizationId, ProjectId, SprintDate, SprintEvent, SprintId, SprintName,
    };

    use super::sprint_event_row;

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-26T15:00:00Z").unwrap()
    }

    fn id() -> Id {
        Id::new_v7(now())
    }

    #[test]
    fn sprint_events_store_their_fields_without_the_goal() {
        let event_id = id();
        let organization_id = OrganizationId::new(id());
        let project_id = ProjectId::new(id());
        let sprint_id = SprintId::new(id());
        let account_id = AccountId::new(id());
        let name = SprintName::new("Entrega").unwrap();
        let sprint_start_date = SprintDate::parse("2026-12-01").unwrap();
        let sprint_end_date = SprintDate::parse("2026-12-14").unwrap();
        let start_date = Some(sprint_start_date);
        let end_date = Some(sprint_end_date);
        let events = [
            SprintEvent::SprintCreated {
                event_id,
                organization_id,
                project_id,
                sprint_id,
                name: name.clone(),
                start_date,
                end_date,
                account_id,
                occurred_at: now(),
            },
            SprintEvent::SprintEdited {
                event_id,
                organization_id,
                project_id,
                sprint_id,
                revision: 2,
                name,
                start_date,
                end_date,
                account_id,
                occurred_at: now(),
            },
            SprintEvent::SprintStarted {
                event_id,
                organization_id,
                project_id,
                sprint_id,
                revision: 3,
                name: SprintName::new("Entrega").unwrap(),
                start_date: sprint_start_date,
                end_date: sprint_end_date,
                account_id,
                occurred_at: now(),
            },
        ];

        for (event, kind) in
            events
                .into_iter()
                .zip(["SprintCreated", "SprintEdited", "SprintStarted"])
        {
            let row = sprint_event_row(&event);
            let payload: serde_json::Value = serde_json::from_str(&row.payload).unwrap();
            assert_eq!(row.id, event_id.to_string());
            assert_eq!(row.kind, kind);
            assert_eq!(row.occurred_at, now());
            assert_eq!(
                payload["organization_id"],
                organization_id.as_id().to_string()
            );
            assert_eq!(payload["project_id"], project_id.as_id().to_string());
            assert_eq!(payload["sprint_id"], sprint_id.as_id().to_string());
            assert_eq!(payload["name"], "Entrega");
            assert_eq!(payload["start_date"], "2026-12-01");
            assert_eq!(payload["end_date"], "2026-12-14");
            assert_eq!(payload["account_id"], account_id.as_id().to_string());
            assert!(payload.get("goal").is_none());
            if kind == "SprintEdited" {
                assert_eq!(payload["revision"], 2);
            }
            if kind == "SprintStarted" {
                assert_eq!(payload["revision"], 3);
            }
        }
    }
}

#[cfg(test)]
mod version_history {
    #![allow(clippy::unwrap_used)]

    use ceiba_kernel::{Id, Timestamp};
    use ceiba_planning::domain::{
        AccountId, OrganizationId, ProjectId, Version, VersionAttributes, VersionChange, VersionId,
    };

    use super::version_event_row;

    #[test]
    fn version_events_store_their_fields_without_the_description() {
        let now = Timestamp::parse_rfc3339("2026-12-24T10:00:00Z").unwrap();
        let id = || Id::new_v7(now);
        let change = || VersionChange {
            event_id: id(),
            actor: AccountId::new(id()),
            now,
        };
        let attributes = |name| VersionAttributes {
            name,
            description: Some("Secreto"),
            release_date: Some("2027-01-15"),
        };
        let (version, created) = Version::create(
            VersionId::new(id()),
            OrganizationId::new(id()),
            ProjectId::new(id()),
            attributes("1.0"),
            change(),
        )
        .unwrap();
        let (edited, edit) = version.edit(attributes("1.1"), change()).unwrap();
        let (_, released) = edited.release(None, change()).unwrap();
        for (event, kind, name, revision) in [
            (created, "VersionCreated", "1.0", None),
            (edit.unwrap(), "VersionEdited", "1.1", Some(2)),
            (released, "VersionReleased", "1.1", Some(3)),
        ] {
            let row = version_event_row(&event);
            let payload: serde_json::Value = serde_json::from_str(&row.payload).unwrap();
            assert_eq!((row.id, row.kind), (event.id().to_string(), kind));
            assert_eq!(row.occurred_at, now);
            assert_eq!(payload["version_id"], version.id().as_id().to_string());
            assert_eq!(
                payload["project_id"],
                version.project_id().as_id().to_string()
            );
            assert_eq!(payload["name"], name);
            assert_eq!(payload["revision"].as_u64(), revision);
            assert!(!row.payload.contains("Secreto"));
        }
    }
}
