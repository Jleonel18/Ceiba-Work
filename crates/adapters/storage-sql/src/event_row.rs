//! How a domain event is written to a row of `change_event`, shared by both
//! engines.

use ceiba_identity::domain::IdentityEvent;
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::Timestamp;
use ceiba_projects::domain::ProjectEvent;
use ceiba_workflow::domain::{Status, WorkflowEvent};
use serde_json::json;

use crate::issue_row::type_to_text;
use crate::project_row::{role_to_text, template_to_text};
use crate::workflow_row::{category_to_text, workflow_template_to_text};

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
        IdentityEvent::MemberJoinedOrganization {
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
    };
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_identity::domain::{AccountId, KnownDevice, KnownDeviceId, SessionTokenHash};
    use ceiba_kernel::Id;

    use super::*;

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
}
