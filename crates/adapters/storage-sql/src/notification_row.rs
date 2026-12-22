//! How a notification is read from its row, shared by both engines (E9-1).

use ceiba_kernel::{Id, Timestamp};
use ceiba_notifications::application::ports::StorageError;
use ceiba_notifications::domain::{
    AccountId, IssueId, Notification, NotificationId, OrganizationId, ProjectId, Reason,
};

use crate::error::notification_storage_error;

/// What a statement returns has no order.
pub(crate) fn oldest_first(mut notifications: Vec<Notification>) -> Vec<Notification> {
    notifications.sort_by_key(|one| (one.occurred_at, one.id));
    notifications
}

/// The columns of a row, as read; the identifiers as text.
pub(crate) struct NotificationColumns {
    pub id: String,
    pub recipient_id: String,
    pub event_id: String,
    pub organization_id: String,
    pub project_id: String,
    pub issue_id: String,
    pub issue_number: i64,
    pub issue_title: String,
    pub actor_name: String,
    pub reason: String,
    pub status_name: Option<String>,
    pub occurred_at: Timestamp,
    pub read_at: Option<Timestamp>,
}

pub(crate) fn notification_from_columns(
    columns: NotificationColumns,
) -> Result<Notification, StorageError> {
    let id = |text: &str| -> Result<Id, StorageError> {
        text.parse().map_err(|_| {
            notification_storage_error(format!("stored identifier {text:?} is not a UUID"))
        })
    };
    let reason = Reason::from_parts(&columns.reason, columns.status_name).ok_or_else(|| {
        notification_storage_error(format!("stored reason {:?} is not valid", columns.reason))
    })?;
    Ok(Notification {
        id: NotificationId::new(id(&columns.id)?),
        recipient_id: AccountId::new(id(&columns.recipient_id)?),
        event_id: id(&columns.event_id)?,
        organization_id: OrganizationId::new(id(&columns.organization_id)?),
        project_id: ProjectId::new(id(&columns.project_id)?),
        issue_id: IssueId::new(id(&columns.issue_id)?),
        issue_number: u32::try_from(columns.issue_number).map_err(|_| {
            notification_storage_error(format!(
                "stored number {} is not valid",
                columns.issue_number
            ))
        })?,
        issue_title: columns.issue_title,
        actor_name: columns.actor_name,
        reason,
        occurred_at: columns.occurred_at,
        read_at: columns.read_at,
    })
}
