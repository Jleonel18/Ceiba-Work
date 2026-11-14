//! How a domain event is written to a row of `change_event`, shared by both
//! engines.

use ceiba_identity::domain::IdentityEvent;
use ceiba_kernel::Timestamp;
use ceiba_projects::domain::ProjectEvent;
use serde_json::json;

use crate::project_row::{role_to_text, template_to_text};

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
    };
    EventRow {
        id: event.id().to_string(),
        kind: event.name(),
        payload: payload.to_string(),
        occurred_at: event.occurred_at(),
    }
}
