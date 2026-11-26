use ceiba_kernel::{BudgetAnswer, BudgetError, Id, Timestamp, WriteBudget, budget_answer};
use sqlx::PgPool;

use crate::error::budget_error;

/// The budgets of writes in PostgreSQL (D51), shared by every instance of
/// the server: one atomic upsert per write.
#[derive(Debug, Clone)]
pub struct PostgresWriteBudget {
    pool: PgPool,
}

impl PostgresWriteBudget {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl WriteBudget for PostgresWriteBudget {
    async fn spend(
        &self,
        key: Id,
        _now: Timestamp,
        budget: u32,
        window_millis: i64,
    ) -> Result<BudgetAnswer, BudgetError> {
        // `_now` is this process's clock; several servers may share the
        // table with skewed clocks, and each would keep restarting the
        // others' window. So the window follows the database's own clock,
        // the same for all (D51). The SET expressions see the row as it
        // was; EXCLUDED holds the instant of this write.
        let (started, spent, now_millis): (i64, i64, i64) = sqlx::query_as(
            "INSERT INTO write_budget (account_id, window_started_ms, spent, counted_at_ms)
             SELECT $1::uuid, clock.now_ms, 1, clock.now_ms
             FROM (SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint AS now_ms) AS clock
             WHERE true
             ON CONFLICT (account_id) DO UPDATE SET
                 window_started_ms = CASE
                     WHEN EXCLUDED.counted_at_ms >= write_budget.window_started_ms + $2
                       OR EXCLUDED.counted_at_ms < write_budget.window_started_ms - $2
                     THEN EXCLUDED.counted_at_ms
                     ELSE write_budget.window_started_ms END,
                 spent = CASE
                     WHEN EXCLUDED.counted_at_ms >= write_budget.window_started_ms + $2
                       OR EXCLUDED.counted_at_ms < write_budget.window_started_ms - $2
                     THEN 1
                     ELSE write_budget.spent + 1 END,
                 counted_at_ms = EXCLUDED.counted_at_ms
             RETURNING window_started_ms, spent, counted_at_ms",
        )
        .bind(key.to_string())
        .bind(window_millis)
        .fetch_one(&self.pool)
        .await
        .map_err(budget_error)?;
        Ok(budget_answer(
            started,
            spent,
            now_millis,
            budget,
            window_millis,
        ))
    }
}
