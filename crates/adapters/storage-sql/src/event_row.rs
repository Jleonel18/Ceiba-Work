//! How a domain event is written to a row of `change_event`, shared by both
//! engines.

use ceiba_identity::domain::IdentityEvent;
use ceiba_kernel::Timestamp;
use serde_json::json;

use crate::account_row::server_role_to_text;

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
            server_role,
            // In their own columns.
            event_id: _,
            occurred_at: _,
        } => json!({
            "account_id": account_id.as_id().to_string(),
            "username": username.as_str(),
            "server_role": server_role_to_text(*server_role),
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
            account_id,
            issued_by,
            expires_at,
            event_id: _,
            occurred_at: _,
        } => json!({
            "reset_id": reset_id.as_id().to_string(),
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
