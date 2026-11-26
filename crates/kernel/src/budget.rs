//! The budget of writes of each account (D51): a port, so every instance of
//! the server counts against the same stored budget.

use std::future::Future;

use crate::{Id, Timestamp};

/// What spending one write answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetAnswer {
    /// Counted, within the budget of the current window.
    Spent,
    /// Over the budget: the window ends in `retry_after_millis`.
    Exhausted { retry_after_millis: i64 },
}

/// Failure of the storage behind a [`WriteBudget`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetError {
    pub message: String,
}

/// The stored budgets, one fixed window per key.
pub trait WriteBudget {
    /// Counts one write of `key` at `now`, refused ones too, in one atomic
    /// step. A window starts with the first write counted after the last
    /// one ended and lasts `window_millis`; if the clock went back by more
    /// than a window, another starts. Within a window, the first `budget`
    /// writes are [`BudgetAnswer::Spent`] and the rest
    /// [`BudgetAnswer::Exhausted`] until it ends.
    ///
    /// `now` is the caller's clock. An adapter shared by several processes
    /// counts with one clock of its own instead, the same for every caller,
    /// so processes with skewed clocks do not restart each other's window.
    fn spend(
        &self,
        key: Id,
        now: Timestamp,
        budget: u32,
        window_millis: i64,
    ) -> impl Future<Output = Result<BudgetAnswer, BudgetError>> + Send;
}

/// Whether the window that started at `started_millis` is over at
/// `now_millis` (ended, or left far behind by a clock that went back), so
/// a new one starts. Shared by the adapters, so they all agree.
pub fn window_is_over(started_millis: i64, now_millis: i64, window_millis: i64) -> bool {
    now_millis >= started_millis.saturating_add(window_millis)
        || now_millis < started_millis.saturating_sub(window_millis)
}

/// The answer for the `spent`-th write of a window that started at
/// `started_millis`.
pub fn answer(
    started_millis: i64,
    spent: i64,
    now_millis: i64,
    budget: u32,
    window_millis: i64,
) -> BudgetAnswer {
    if spent <= i64::from(budget) {
        BudgetAnswer::Spent
    } else {
        BudgetAnswer::Exhausted {
            retry_after_millis: started_millis
                .saturating_add(window_millis)
                .saturating_sub(now_millis)
                .max(0),
        }
    }
}
