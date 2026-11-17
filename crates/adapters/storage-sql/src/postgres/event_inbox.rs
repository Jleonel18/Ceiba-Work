use ceiba_identity::domain::IdentityEvent;
use ceiba_kernel::{Clock, DeliveryError, EventInbox, Id, PendingEvent, Subscription, SystemClock};
use sqlx::{PgPool, Row};
use time::OffsetDateTime;

use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::delivery_error;
use crate::event_decode::{StoredEvent, decode_identity_event};

/// The stored identity events, seen by one subscriber at a time (D29): reads
/// `change_event` and records what each subscriber handled in
/// `event_delivery`.
///
/// Two servers on the same database may deliver the same event at the same
/// time; acknowledging it twice changes nothing. The instant of an
/// acknowledgement is the system clock's: it is a record for the operator,
/// not a fact of the domain.
#[derive(Debug, Clone)]
pub struct PostgresEventInbox {
    pool: PgPool,
}

impl PostgresEventInbox {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl EventInbox<IdentityEvent> for PostgresEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
    ) -> Result<Vec<PendingEvent<IdentityEvent>>, DeliveryError> {
        if subscription.kinds.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        // One placeholder per kind: the values are always bound, never
        // written into the SQL. $1 is the subscriber, $2 the limit.
        let kinds = (0..subscription.kinds.len())
            .map(|index| format!("${}", index + 3))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT e.id::text AS id, e.kind AS kind, e.payload::text AS payload,
                    e.occurred_at AS occurred_at
             FROM change_event e
             WHERE e.kind IN ({kinds})
               AND NOT EXISTS (
                   SELECT 1 FROM event_delivery d
                   WHERE d.subscriber = $1 AND d.event_id = e.id)
             ORDER BY e.occurred_at, e.id
             LIMIT $2"
        );
        // The text is built only from placeholders.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(subscription.name)
            .bind(i64::try_from(limit).unwrap_or(i64::MAX));
        for kind in subscription.kinds {
            query = query.bind(*kind);
        }
        let rows = query.fetch_all(&self.pool).await.map_err(delivery_error)?;
        rows.iter()
            .map(|row| {
                let occurred_at: OffsetDateTime =
                    row.try_get("occurred_at").map_err(delivery_error)?;
                decode_identity_event(&StoredEvent {
                    id: row.try_get("id").map_err(delivery_error)?,
                    kind: row.try_get("kind").map_err(delivery_error)?,
                    payload: row.try_get("payload").map_err(delivery_error)?,
                    occurred_at: timestamp_from_sql(occurred_at)
                        .map_err(|error| delivery_error(error.message))?,
                })
            })
            .collect()
    }

    async fn acknowledge(&self, subscriber: &'static str, event: Id) -> Result<(), DeliveryError> {
        sqlx::query(
            "INSERT INTO event_delivery (subscriber, event_id, delivered_at)
             VALUES ($1, $2::uuid, $3)
             ON CONFLICT (subscriber, event_id) DO NOTHING",
        )
        .bind(subscriber)
        .bind(event.to_string())
        .bind(timestamp_to_sql(SystemClock.now()))
        .execute(&self.pool)
        .await
        .map_err(delivery_error)?;
        Ok(())
    }
}
