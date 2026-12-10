//! The contract of [`WriteBudget`] (D51), run against every adapter.

#![allow(clippy::unwrap_used)]

use crate::{BudgetAnswer, Id, Timestamp, WriteBudget};

const WINDOW: i64 = 60_000;

fn at(millis: i64) -> Timestamp {
    Timestamp::from_unix_millis(1_800_000_000_000 + millis).unwrap()
}

/// A key no other test uses: the random bits of a UUID v7.
fn fresh() -> Id {
    Id::new_v7(Timestamp::UNIX_EPOCH)
}

// Every adapter.

/// Within a window the budget is spent, and then refused with the time
/// left of the window.
pub async fn spends_the_budget_and_then_refuses<B: WriteBudget>(budget: &B) {
    let account = fresh();
    for _ in 0..3 {
        assert_eq!(
            budget.spend(account, at(0), 3, WINDOW).await.unwrap(),
            BudgetAnswer::Spent
        );
    }
    match budget.spend(account, at(0), 3, WINDOW).await.unwrap() {
        BudgetAnswer::Exhausted { retry_after_millis } => {
            assert!(
                (1..=WINDOW).contains(&retry_after_millis),
                "{retry_after_millis}"
            );
        }
        BudgetAnswer::Spent => panic!("a fourth write within the window is refused"),
    }
}

// Adapters that count with the instant they are given (one process).

/// Within a window, the budget is spent and then refused until it ends;
/// a new window starts after it.
pub async fn spends_within_a_window_and_starts_another<B: WriteBudget>(budget: &B) {
    let account = fresh();
    for _ in 0..3 {
        assert_eq!(
            budget.spend(account, at(0), 3, WINDOW).await.unwrap(),
            BudgetAnswer::Spent
        );
    }
    assert_eq!(
        budget.spend(account, at(15_000), 3, WINDOW).await.unwrap(),
        BudgetAnswer::Exhausted {
            retry_after_millis: 45_000
        }
    );
    // Refused writes count too, and the window does not move.
    assert_eq!(
        budget.spend(account, at(59_999), 3, WINDOW).await.unwrap(),
        BudgetAnswer::Exhausted {
            retry_after_millis: 1
        }
    );
    assert_eq!(
        budget.spend(account, at(60_000), 3, WINDOW).await.unwrap(),
        BudgetAnswer::Spent
    );
}

/// Each key has its own budget; zero refuses every write.
pub async fn keys_are_apart_and_zero_refuses<B: WriteBudget>(budget: &B) {
    let (first, second, third) = (fresh(), fresh(), fresh());
    assert_eq!(
        budget.spend(first, at(0), 1, WINDOW).await.unwrap(),
        BudgetAnswer::Spent
    );
    assert!(matches!(
        budget.spend(first, at(1), 1, WINDOW).await.unwrap(),
        BudgetAnswer::Exhausted { .. }
    ));
    assert_eq!(
        budget.spend(second, at(1), 1, WINDOW).await.unwrap(),
        BudgetAnswer::Spent
    );
    assert!(matches!(
        budget.spend(third, at(0), 0, WINDOW).await.unwrap(),
        BudgetAnswer::Exhausted { .. }
    ));
}

/// A clock that went back by more than a window starts another, so the key
/// does not wait for the clock to catch up.
pub async fn a_clock_far_back_starts_another_window<B: WriteBudget>(budget: &B) {
    let account = fresh();
    assert_eq!(
        budget.spend(account, at(200_000), 1, WINDOW).await.unwrap(),
        BudgetAnswer::Spent
    );
    assert_eq!(
        budget.spend(account, at(100_000), 1, WINDOW).await.unwrap(),
        BudgetAnswer::Spent
    );
}

// Every adapter.

/// Writes at the same time never all see room left: exactly the budget is
/// spent.
pub async fn writes_at_the_same_time_spend_exactly_the_budget<B: WriteBudget + Sync>(budget: &B) {
    let account = fresh();
    let answers =
        futures::future::join_all((0..10).map(|_| budget.spend(account, at(0), 4, WINDOW))).await;
    let spent = answers
        .into_iter()
        .filter(|answer| *answer.as_ref().unwrap() == BudgetAnswer::Spent)
        .count();
    assert_eq!(spent, 4);
}

// Adapters shared by several processes (D51): they count with one clock of
// their own, so callers with skewed clocks still share one window.

/// Callers whose clocks differ by more than a window do not restart each
/// other's window: the budget still runs out.
pub async fn skewed_callers_share_one_window<B: WriteBudget>(budget: &B) {
    let account = fresh();
    assert_eq!(
        budget.spend(account, at(0), 2, WINDOW).await.unwrap(),
        BudgetAnswer::Spent
    );
    assert_eq!(
        budget.spend(account, at(120_000), 2, WINDOW).await.unwrap(),
        BudgetAnswer::Spent
    );
    assert!(matches!(
        budget.spend(account, at(0), 2, WINDOW).await.unwrap(),
        BudgetAnswer::Exhausted { .. }
    ));
}
