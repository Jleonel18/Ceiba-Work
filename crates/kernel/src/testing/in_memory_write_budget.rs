use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::budget::{answer, window_is_over};
use crate::{BudgetAnswer, BudgetError, Id, Timestamp, WriteBudget};

/// The budgets in memory, under one lock (D51): one process, so it counts
/// with the instant it is given.
#[derive(Debug, Default)]
pub struct InMemoryWriteBudget {
    /// Per key: the start of its window and the writes counted in it.
    windows: Mutex<HashMap<Id, (i64, i64)>>,
}

impl InMemoryWriteBudget {
    pub fn new() -> Self {
        Self::default()
    }
}

impl WriteBudget for InMemoryWriteBudget {
    async fn spend(
        &self,
        key: Id,
        now: Timestamp,
        budget: u32,
        window_millis: i64,
    ) -> Result<BudgetAnswer, BudgetError> {
        let now_millis = now.as_unix_millis();
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        let window = windows.entry(key).or_insert((now_millis, 0));
        if window_is_over(window.0, now_millis, window_millis) {
            *window = (now_millis, 0);
        }
        window.1 += 1;
        Ok(answer(
            window.0,
            window.1,
            now_millis,
            budget,
            window_millis,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::InMemoryWriteBudget;
    use crate::testing::write_budget_contract as contract;

    #[test]
    fn spends_within_a_window_and_starts_another() {
        futures::executor::block_on(contract::spends_within_a_window_and_starts_another(
            &InMemoryWriteBudget::new(),
        ));
    }

    #[test]
    fn spends_the_budget_and_then_refuses() {
        futures::executor::block_on(contract::spends_the_budget_and_then_refuses(
            &InMemoryWriteBudget::new(),
        ));
    }

    #[test]
    fn keys_are_apart_and_zero_refuses() {
        futures::executor::block_on(contract::keys_are_apart_and_zero_refuses(
            &InMemoryWriteBudget::new(),
        ));
    }

    #[test]
    fn a_clock_far_back_starts_another_window() {
        futures::executor::block_on(contract::a_clock_far_back_starts_another_window(
            &InMemoryWriteBudget::new(),
        ));
    }

    #[test]
    fn writes_at_the_same_time_spend_exactly_the_budget() {
        futures::executor::block_on(contract::writes_at_the_same_time_spend_exactly_the_budget(
            &InMemoryWriteBudget::new(),
        ));
    }
}
