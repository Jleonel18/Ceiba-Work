use ceiba_identity::domain::IdentityEvent;
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::{DeliveryError, EventInbox, Id, PendingEvent, Subscription, Timestamp};
use ceiba_planning::domain::{SprintEvent, VersionEvent};
use ceiba_projects::domain::ProjectEvent;
use ceiba_workflow::domain::WorkflowEvent;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;

use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::delivery_error;
use crate::event_decode::{
    StoredEvent, decode_identity_event, decode_issue_event, decode_project_event,
    decode_sprint_event, decode_version_event, decode_workflow_event,
};

/// The stored events of identity, projects and workflow, seen by one subscriber at a time (D29): reads
/// `change_event`, records what each subscriber handled in `event_delivery`
/// and how long a failed event waits in `event_failure`.
///
/// Two servers on the same database may deliver the same event at the same
/// time; acknowledging it twice changes nothing. The instants, of a
/// delivery and of the end of a wait, come from the caller: the kernel's
/// clock.
#[derive(Debug, Clone)]
pub struct PostgresEventInbox {
    pool: PgPool,
}

impl PostgresEventInbox {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl PostgresEventInbox {
    /// The pending events of `subscription`, each decoded with `decode`.
    async fn pending_decoded<E>(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
        decode: fn(&StoredEvent) -> Result<PendingEvent<E>, DeliveryError>,
    ) -> Result<Vec<PendingEvent<E>>, DeliveryError> {
        if subscription.kinds.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        // One placeholder per kind: the values are always bound, never
        // written into the SQL. $1 is the subscriber, $2 the limit, $3 now.
        let kinds = (0..subscription.kinds.len())
            .map(|index| format!("${}", index + 4))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT e.id::text AS id, e.kind AS kind, e.payload::text AS payload,
                    e.occurred_at AS occurred_at,
                    COALESCE(f.attempts, 0) AS attempts
             FROM change_event e
             LEFT JOIN event_failure f ON f.subscriber = $1 AND f.event_id = e.id
             WHERE e.kind IN ({kinds})
               AND NOT EXISTS (
                   SELECT 1 FROM event_delivery d
                   WHERE d.subscriber = $1 AND d.event_id = e.id)
               AND (f.retry_at IS NULL OR f.retry_at <= $3)
             ORDER BY COALESCE(f.retry_at, e.occurred_at), e.id
             LIMIT $2"
        );
        // The text is built only from placeholders.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(subscription.name)
            .bind(i64::try_from(limit).unwrap_or(i64::MAX))
            .bind(timestamp_to_sql(now));
        for kind in subscription.kinds {
            query = query.bind(*kind);
        }
        let rows = query.fetch_all(&self.pool).await.map_err(delivery_error)?;
        rows.iter()
            .map(|row| {
                let occurred_at: OffsetDateTime =
                    row.try_get("occurred_at").map_err(delivery_error)?;
                let attempts: i32 = row.try_get("attempts").map_err(delivery_error)?;
                let mut pending = decode(&StoredEvent {
                    id: row.try_get("id").map_err(delivery_error)?,
                    kind: row.try_get("kind").map_err(delivery_error)?,
                    payload: row.try_get("payload").map_err(delivery_error)?,
                    occurred_at: timestamp_from_sql(occurred_at)
                        .map_err(|error| delivery_error(error.message))?,
                })?;
                pending.attempts = u32::try_from(attempts).map_err(|_| {
                    delivery_error(format!("stored attempts {attempts} is invalid"))
                })?;
                Ok(pending)
            })
            .collect()
    }

    async fn acknowledge_event(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> Result<(), DeliveryError> {
        // The delivery and the end of the wait are one step: an event never
        // stays delivered and waiting at once.
        let mut transaction = self.pool.begin().await.map_err(delivery_error)?;
        sqlx::query(
            "INSERT INTO event_delivery (subscriber, event_id, delivered_at)
             VALUES ($1, $2::uuid, $3)
             ON CONFLICT (subscriber, event_id) DO NOTHING",
        )
        .bind(subscriber)
        .bind(event.to_string())
        .bind(timestamp_to_sql(at))
        .execute(&mut *transaction)
        .await
        .map_err(delivery_error)?;
        sqlx::query("DELETE FROM event_failure WHERE subscriber = $1 AND event_id = $2::uuid")
            .bind(subscriber)
            .bind(event.to_string())
            .execute(&mut *transaction)
            .await
            .map_err(delivery_error)?;
        transaction.commit().await.map_err(delivery_error)
    }

    async fn record_event_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        sqlx::query(
            "INSERT INTO event_failure (subscriber, event_id, attempts, retry_at)
             VALUES ($1, $2::uuid, $3, $4)
             ON CONFLICT (subscriber, event_id)
             DO UPDATE SET attempts = excluded.attempts, retry_at = excluded.retry_at",
        )
        .bind(subscriber)
        .bind(event.to_string())
        .bind(i32::try_from(attempts).unwrap_or(i32::MAX))
        .bind(timestamp_to_sql(retry_at))
        .execute(&self.pool)
        .await
        .map_err(delivery_error)?;
        Ok(())
    }
}

impl EventInbox<IdentityEvent> for PostgresEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
    ) -> Result<Vec<PendingEvent<IdentityEvent>>, DeliveryError> {
        self.pending_decoded(subscription, limit, now, decode_identity_event)
            .await
    }

    async fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.acknowledge_event(subscriber, event, at).await
    }

    async fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.record_event_failure(subscriber, event, attempts, retry_at)
            .await
    }
}

impl EventInbox<ProjectEvent> for PostgresEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
    ) -> Result<Vec<PendingEvent<ProjectEvent>>, DeliveryError> {
        self.pending_decoded(subscription, limit, now, decode_project_event)
            .await
    }

    async fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.acknowledge_event(subscriber, event, at).await
    }

    async fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.record_event_failure(subscriber, event, attempts, retry_at)
            .await
    }
}

impl EventInbox<WorkflowEvent> for PostgresEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
    ) -> Result<Vec<PendingEvent<WorkflowEvent>>, DeliveryError> {
        self.pending_decoded(subscription, limit, now, decode_workflow_event)
            .await
    }

    async fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.acknowledge_event(subscriber, event, at).await
    }

    async fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.record_event_failure(subscriber, event, attempts, retry_at)
            .await
    }
}

impl EventInbox<SprintEvent> for PostgresEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
    ) -> Result<Vec<PendingEvent<SprintEvent>>, DeliveryError> {
        self.pending_decoded(subscription, limit, now, decode_sprint_event)
            .await
    }

    async fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.acknowledge_event(subscriber, event, at).await
    }

    async fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.record_event_failure(subscriber, event, attempts, retry_at)
            .await
    }
}

impl EventInbox<VersionEvent> for PostgresEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
    ) -> Result<Vec<PendingEvent<VersionEvent>>, DeliveryError> {
        self.pending_decoded(subscription, limit, now, decode_version_event)
            .await
    }

    async fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.acknowledge_event(subscriber, event, at).await
    }

    async fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.record_event_failure(subscriber, event, attempts, retry_at)
            .await
    }
}

impl EventInbox<IssueEvent> for PostgresEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
    ) -> Result<Vec<PendingEvent<IssueEvent>>, DeliveryError> {
        self.pending_decoded(subscription, limit, now, decode_issue_event)
            .await
    }

    async fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.acknowledge_event(subscriber, event, at).await
    }

    async fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.record_event_failure(subscriber, event, attempts, retry_at)
            .await
    }
}
