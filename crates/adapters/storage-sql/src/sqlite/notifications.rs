use ceiba_kernel::Timestamp;
use ceiba_notifications::application::ports::{NotificationRepository, StorageError};
use ceiba_notifications::domain::{
    AccountId, IssueId, Notification, NotificationId, OrganizationId,
};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use super::{timestamp_from_text, timestamp_to_text};
use crate::error::notification_storage_error;
use crate::notification_row::{NotificationColumns, notification_from_columns, oldest_first};

/// The notifications of the bell, in the `notification` table of a SQLite
/// database (E9-1).
#[derive(Debug, Clone)]
pub struct SqliteNotificationRepository {
    pool: SqlitePool,
}

impl SqliteNotificationRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn from_row(row: &SqliteRow) -> Result<Notification, StorageError> {
    let text = |column: &str| -> Result<String, StorageError> {
        row.try_get(column).map_err(notification_storage_error)
    };
    let instant = |text: &str| {
        timestamp_from_text(text).map_err(|error| notification_storage_error(error.message))
    };
    let read_at: Option<String> = row.try_get("read_at").map_err(notification_storage_error)?;
    notification_from_columns(NotificationColumns {
        id: text("id")?,
        recipient_id: text("recipient_id")?,
        event_id: text("event_id")?,
        organization_id: text("organization_id")?,
        project_id: text("project_id")?,
        issue_id: text("issue_id")?,
        issue_number: row
            .try_get("issue_number")
            .map_err(notification_storage_error)?,
        issue_title: text("issue_title")?,
        actor_name: text("actor_name")?,
        reason: text("reason")?,
        status_name: row
            .try_get("status_name")
            .map_err(notification_storage_error)?,
        occurred_at: instant(&text("occurred_at")?)?,
        read_at: read_at.as_deref().map(instant).transpose()?,
    })
}

impl NotificationRepository for SqliteNotificationRepository {
    async fn add(
        &self,
        notifications: &[Notification],
        relay_at: Timestamp,
    ) -> Result<(), StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(notification_storage_error)?;
        for new in notifications {
            sqlx::query(
                "INSERT INTO notification
                     (id, recipient_id, event_id, organization_id, project_id, issue_id,
                      issue_number, issue_title, actor_name, reason, status_name, occurred_at,
                      read_at, relay_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT (recipient_id, event_id) DO NOTHING",
            )
            .bind(new.id.as_id().to_string())
            .bind(new.recipient_id.as_id().to_string())
            .bind(new.event_id.to_string())
            .bind(new.organization_id.as_id().to_string())
            .bind(new.project_id.as_id().to_string())
            .bind(new.issue_id.as_id().to_string())
            .bind(i64::from(new.issue_number))
            .bind(&new.issue_title)
            .bind(&new.actor_name)
            .bind(new.reason.id())
            .bind(new.reason.status())
            .bind(timestamp_to_text(new.occurred_at))
            .bind(new.read_at.map(timestamp_to_text))
            .bind(timestamp_to_text(relay_at))
            .execute(&mut *transaction)
            .await
            .map_err(notification_storage_error)?;
        }
        transaction
            .commit()
            .await
            .map_err(notification_storage_error)
    }

    async fn latest(
        &self,
        recipient: AccountId,
        organization: OrganizationId,
        limit: usize,
    ) -> Result<Vec<Notification>, StorageError> {
        sqlx::query(
            "SELECT id, recipient_id, event_id, organization_id, project_id, issue_id,
                    issue_number, issue_title, actor_name, reason, status_name, occurred_at,
                    read_at
             FROM notification
             WHERE recipient_id = ?1 AND organization_id = ?2
             ORDER BY occurred_at DESC, id DESC
             LIMIT ?3",
        )
        .bind(recipient.as_id().to_string())
        .bind(organization.as_id().to_string())
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(notification_storage_error)?
        .iter()
        .map(from_row)
        .collect()
    }

    async fn mark_read(
        &self,
        recipient: AccountId,
        organization: OrganizationId,
        ids: &[NotificationId],
        at: Timestamp,
    ) -> Result<(), StorageError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(notification_storage_error)?;
        for id in ids {
            sqlx::query(
                "UPDATE notification SET read_at = ?1, relay_at = NULL
                 WHERE id = ?2 AND recipient_id = ?3 AND organization_id = ?4
                   AND read_at IS NULL",
            )
            .bind(timestamp_to_text(at))
            .bind(id.as_id().to_string())
            .bind(recipient.as_id().to_string())
            .bind(organization.as_id().to_string())
            .execute(&mut *transaction)
            .await
            .map_err(notification_storage_error)?;
        }
        transaction
            .commit()
            .await
            .map_err(notification_storage_error)
    }

    async fn take_due(
        &self,
        now: Timestamp,
        until: Timestamp,
    ) -> Result<Vec<Notification>, StorageError> {
        // One statement, so only one gets each.
        let taken = sqlx::query(
            "UPDATE notification SET relay_at = ?2
             WHERE relay_at IS NOT NULL AND read_at IS NULL
               AND (recipient_id, organization_id) =
                   (SELECT recipient_id, organization_id
                    FROM notification
                    WHERE relay_at <= ?1 AND read_at IS NULL
                    ORDER BY relay_at
                    LIMIT 1)
             RETURNING id, recipient_id, event_id, organization_id, project_id, issue_id,
                       issue_number, issue_title, actor_name, reason, status_name, occurred_at,
                       read_at",
        )
        .bind(timestamp_to_text(now))
        .bind(timestamp_to_text(until))
        .fetch_all(&self.pool)
        .await
        .map_err(notification_storage_error)?;
        let taken = taken.iter().map(from_row).collect::<Result<_, _>>()?;
        Ok(oldest_first(taken))
    }

    async fn relayed(&self, ids: &[NotificationId]) -> Result<(), StorageError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(notification_storage_error)?;
        for id in ids {
            sqlx::query("UPDATE notification SET relay_at = NULL WHERE id = ?1")
                .bind(id.as_id().to_string())
                .execute(&mut *transaction)
                .await
                .map_err(notification_storage_error)?;
        }
        transaction
            .commit()
            .await
            .map_err(notification_storage_error)
    }

    async fn forget_issue(&self, issue: IssueId) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM notification WHERE issue_id = ?1")
            .bind(issue.as_id().to_string())
            .execute(&self.pool)
            .await
            .map_err(notification_storage_error)?;
        Ok(())
    }
}
