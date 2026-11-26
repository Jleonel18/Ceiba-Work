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
        now: Timestamp,
        budget: u32,
        window_millis: i64,
    ) -> Result<BudgetAnswer, BudgetError> {
        let now_millis = now.as_unix_millis();
        // The SET expressions see the row as it was, so both use the same
        // test of whether its window is over (`window_is_over`).
        let (started, spent): (i64, i64) = sqlx::query_as(
            "INSERT INTO write_budget (account_id, window_started_ms, spent)
             VALUES ($1::uuid, $2, 1)
             ON CONFLICT (account_id) DO UPDATE SET
                 window_started_ms = CASE
                     WHEN $2 >= write_budget.window_started_ms + $3
                       OR $2 < write_budget.window_started_ms - $3 THEN $2
                     ELSE write_budget.window_started_ms END,
                 spent = CASE
                     WHEN $2 >= write_budget.window_started_ms + $3
                       OR $2 < write_budget.window_started_ms - $3 THEN 1
                     ELSE write_budget.spent + 1 END
             RETURNING window_started_ms, spent",
        )
        .bind(key.to_string())
        .bind(now_millis)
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
