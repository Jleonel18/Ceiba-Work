use ceiba_kernel::Timestamp;
use ceiba_notifications::application::ports::{NotificationRepository, StorageError};
use ceiba_notifications::domain::{
    AccountId, IssueId, Notification, NotificationId, OrganizationId,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

use super::{advisory_lock_key, timestamp_from_sql, timestamp_to_sql};
use crate::error::notification_storage_error;
use crate::notification_row::{NotificationColumns, notification_from_columns, oldest_first};

/// The notifications of the bell, in the `notification` table of a PostgreSQL
/// database (E9-1).
#[derive(Debug, Clone)]
pub struct PostgresNotificationRepository {
    pool: PgPool,
}

impl PostgresNotificationRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn from_row(row: &PgRow) -> Result<Notification, StorageError> {
    let text = |column: &str| -> Result<String, StorageError> {
        row.try_get(column).map_err(notification_storage_error)
    };
    let instant = |value| {
        timestamp_from_sql(value).map_err(|error| notification_storage_error(error.message))
    };
    let read_at: Option<_> = row.try_get("read_at").map_err(notification_storage_error)?;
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
        occurred_at: instant(
            row.try_get("occurred_at")
                .map_err(notification_storage_error)?,
        )?,
        read_at: read_at.map(instant).transpose()?,
    })
}

impl NotificationRepository for PostgresNotificationRepository {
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
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, $5::uuid, $6::uuid,
                          $7, $8, $9, $10, $11, $12, $13, $14)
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
            .bind(timestamp_to_sql(new.occurred_at))
            .bind(new.read_at.map(timestamp_to_sql))
            .bind(timestamp_to_sql(relay_at))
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
            "SELECT id::text, recipient_id::text, event_id::text, organization_id::text,
                    project_id::text, issue_id::text,
                    issue_number, issue_title, actor_name, reason, status_name, occurred_at,
                    read_at
             FROM notification
             WHERE recipient_id = $1::uuid AND organization_id = $2::uuid
             ORDER BY occurred_at DESC, id DESC
             LIMIT $3",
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
                "UPDATE notification SET read_at = $1, relay_at = NULL
                 WHERE id = $2::uuid AND recipient_id = $3::uuid
                   AND organization_id = $4::uuid AND read_at IS NULL",
            )
            .bind(timestamp_to_sql(at))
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
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(notification_storage_error)?;
        // One at a time: otherwise two could each take a part of what the
        // same person has.
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(advisory_lock_key("notification", "relay"))
            .execute(&mut *transaction)
            .await
            .map_err(notification_storage_error)?;
        // What somebody is reading right now is skipped, not waited for: it
        // is about to be read, and waiting could deadlock.
        let taken = sqlx::query(
            "WITH next AS (
                 SELECT recipient_id, organization_id
                 FROM notification
                 WHERE relay_at <= $1 AND read_at IS NULL
                 ORDER BY relay_at
                 LIMIT 1
             ), due AS (
                 SELECT notification.id
                 FROM notification JOIN next USING (recipient_id, organization_id)
                 WHERE relay_at IS NOT NULL AND read_at IS NULL
                 FOR UPDATE OF notification SKIP LOCKED
             )
             UPDATE notification SET relay_at = $2
             WHERE id IN (SELECT id FROM due)
             RETURNING id::text, recipient_id::text, event_id::text, organization_id::text,
                       project_id::text, issue_id::text,
                       issue_number, issue_title, actor_name, reason, status_name, occurred_at,
                       read_at",
        )
        .bind(timestamp_to_sql(now))
        .bind(timestamp_to_sql(until))
        .fetch_all(&mut *transaction)
        .await
        .map_err(notification_storage_error)?;
        transaction
            .commit()
            .await
            .map_err(notification_storage_error)?;
        let taken = taken.iter().map(from_row).collect::<Result<_, _>>()?;
        Ok(oldest_first(taken))
    }

    async fn relayed(&self, ids: &[NotificationId]) -> Result<(), StorageError> {
        // One by one, so that it never holds one while it waits for another.
        for id in ids {
            sqlx::query("UPDATE notification SET relay_at = NULL WHERE id = $1::uuid")
                .bind(id.as_id().to_string())
                .execute(&self.pool)
                .await
                .map_err(notification_storage_error)?;
        }
        Ok(())
    }

    async fn forget_issue(&self, issue: IssueId) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM notification WHERE issue_id = $1::uuid")
            .bind(issue.as_id().to_string())
            .execute(&self.pool)
            .await
            .map_err(notification_storage_error)?;
        Ok(())
    }
}
