//! Contract of [`LoginAttemptRepository`]: what every adapter must do,
//! whatever its storage.
//!
//! Each function is one case and expects an empty repository. The records
//! belong to usernames, not to accounts, so no account is stored first.

use std::time::Duration;

use ceiba_kernel::Timestamp;

use crate::application::ports::LoginAttemptRepository;
use crate::domain::{AttemptDecision, LoginThrottlePolicy, Username};

const MINUTE: Duration = Duration::from_secs(60);

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap()
}

fn after(duration: Duration) -> Timestamp {
    now().saturating_add(duration)
}

fn username(text: &str) -> Username {
    Username::new(text).unwrap()
}

fn policy() -> LoginThrottlePolicy {
    LoginThrottlePolicy::standard()
}

async fn attempt<R: LoginAttemptRepository>(
    attempts: &R,
    name: &str,
    at: Timestamp,
) -> AttemptDecision {
    attempts
        .register_attempt(&username(name), at, policy())
        .await
        .unwrap()
}

/// `times` attempts in a row at `at`, every one of them allowed.
async fn allowed_attempts<R: LoginAttemptRepository>(
    attempts: &R,
    name: &str,
    times: u32,
    at: Timestamp,
) {
    for _ in 0..times {
        assert_eq!(attempt(attempts, name, at).await, AttemptDecision::Allowed);
    }
}

async fn failures<R: LoginAttemptRepository>(attempts: &R, name: &str) -> Option<u32> {
    attempts
        .find(&username(name))
        .await
        .unwrap()
        .map(|record| record.failures())
}

pub async fn attempts_are_counted_and_stored<R: LoginAttemptRepository>(attempts: &R) {
    assert!(attempts.find(&username("ana")).await.unwrap().is_none());
    allowed_attempts(attempts, "ana", 3, now()).await;

    let record = attempts.find(&username("ana")).await.unwrap().unwrap();
    assert_eq!(record.username(), &username("ana"));
    assert_eq!(record.failures(), 3);
    assert_eq!(record.last_attempt_at(), now());
    assert_eq!(record.locked_until(), None);
}

pub async fn usernames_are_counted_apart<R: LoginAttemptRepository>(attempts: &R) {
    allowed_attempts(attempts, "ana", 5, now()).await;
    allowed_attempts(attempts, "luis", 2, now()).await;
    assert_eq!(failures(attempts, "ana").await, Some(5));
    assert_eq!(failures(attempts, "luis").await, Some(2));
    assert_eq!(failures(attempts, "nadie").await, None);
}

pub async fn reaching_the_threshold_locks_the_next_attempts<R: LoginAttemptRepository>(
    attempts: &R,
) {
    allowed_attempts(attempts, "ana", 5, now()).await;
    let record = attempts.find(&username("ana")).await.unwrap().unwrap();
    assert_eq!(record.locked_until(), Some(after(MINUTE)));

    assert_eq!(
        attempt(attempts, "ana", now()).await,
        AttemptDecision::Locked {
            until: after(MINUTE)
        }
    );
}

pub async fn each_attempt_more_doubles_the_wait_up_to_the_maximum<R: LoginAttemptRepository>(
    attempts: &R,
) {
    allowed_attempts(attempts, "ana", 4, now()).await;
    let mut at = now();
    let mut waits = Vec::new();
    for _ in 0..7 {
        assert_eq!(attempt(attempts, "ana", at).await, AttemptDecision::Allowed);
        let record = attempts.find(&username("ana")).await.unwrap().unwrap();
        let until = record.locked_until().unwrap();
        waits.push((until.as_unix_millis() - at.as_unix_millis()) / 60_000);
        at = until;
    }
    assert_eq!(waits, [1, 2, 4, 8, 15, 15, 15]);
    assert_eq!(failures(attempts, "ana").await, Some(11));
}

pub async fn attempts_while_locked_change_nothing<R: LoginAttemptRepository>(attempts: &R) {
    allowed_attempts(attempts, "ana", 5, now()).await;
    let before = attempts.find(&username("ana")).await.unwrap().unwrap();

    for seconds in [0, 30, 59] {
        assert_eq!(
            attempt(attempts, "ana", after(Duration::from_secs(seconds))).await,
            AttemptDecision::Locked {
                until: after(MINUTE)
            }
        );
    }
    let stored = attempts.find(&username("ana")).await.unwrap().unwrap();
    assert_eq!(stored, before);
}

pub async fn attempts_are_forgotten_after_a_while<R: LoginAttemptRepository>(attempts: &R) {
    allowed_attempts(attempts, "ana", 4, now()).await;
    let forget_after = policy().forget_after;

    assert_eq!(
        attempt(attempts, "ana", after(forget_after)).await,
        AttemptDecision::Allowed
    );
    let record = attempts.find(&username("ana")).await.unwrap().unwrap();
    assert_eq!(record.failures(), 1);
    assert_eq!(record.last_attempt_at(), after(forget_after));
    assert_eq!(record.locked_until(), None);
}

pub async fn clearing_forgets_the_record<R: LoginAttemptRepository>(attempts: &R) {
    allowed_attempts(attempts, "ana", 5, now()).await;
    allowed_attempts(attempts, "luis", 2, now()).await;

    attempts.clear(&username("ana")).await.unwrap();
    assert_eq!(failures(attempts, "ana").await, None);
    assert_eq!(failures(attempts, "luis").await, Some(2));
    // Clearing a username with no record is not an error.
    attempts.clear(&username("nadie")).await.unwrap();

    // The wait is gone, and the count starts again.
    assert_eq!(
        attempt(attempts, "ana", now()).await,
        AttemptDecision::Allowed
    );
    assert_eq!(failures(attempts, "ana").await, Some(1));
}

pub async fn forgetting_idle_records_deletes_only_those<R: LoginAttemptRepository>(attempts: &R) {
    let forget_after = policy().forget_after;
    // Old enough to forget.
    allowed_attempts(attempts, "vieja", 2, now()).await;
    // Recent, and locked.
    allowed_attempts(attempts, "bloqueada", 5, after(forget_after)).await;
    // Recent, one second short of being forgotten.
    let almost = after(Duration::from_secs(1));
    allowed_attempts(attempts, "reciente", 1, almost).await;

    attempts
        .forget_idle(after(forget_after), policy())
        .await
        .unwrap();
    assert_eq!(failures(attempts, "vieja").await, None);
    assert_eq!(failures(attempts, "bloqueada").await, Some(5));
    assert_eq!(failures(attempts, "reciente").await, Some(1));
}

/// A policy whose wait outlasts the time to forget: a locked record is
/// never idle, however old its last attempt.
pub async fn a_locked_record_is_never_forgotten<R: LoginAttemptRepository>(attempts: &R) {
    let patient = LoginThrottlePolicy {
        first_wait: 120 * MINUTE,
        max_wait: 120 * MINUTE,
        ..policy()
    };
    for _ in 0..5 {
        let decision = attempts
            .register_attempt(&username("ana"), now(), patient)
            .await
            .unwrap();
        assert_eq!(decision, AttemptDecision::Allowed);
    }
    attempts
        .forget_idle(after(90 * MINUTE), patient)
        .await
        .unwrap();
    assert_eq!(failures(attempts, "ana").await, Some(5));

    attempts
        .forget_idle(after(120 * MINUTE), patient)
        .await
        .unwrap();
    assert_eq!(failures(attempts, "ana").await, None);
}

/// The heart of the port: attempts at the same time are counted one by one,
/// so they cannot all slip under the limit.
pub async fn attempts_at_the_same_time_are_counted_one_by_one<R: LoginAttemptRepository>(
    attempts: &R,
) {
    let ana = username("ana");
    let all = (0..20).map(|_| attempts.register_attempt(&ana, now(), policy()));
    let decisions = futures::future::join_all(all).await;

    let allowed = decisions
        .iter()
        .filter(|decision| **decision == Ok(AttemptDecision::Allowed))
        .count();
    let locked = decisions
        .iter()
        .filter(|decision| {
            **decision
                == Ok(AttemptDecision::Locked {
                    until: after(MINUTE),
                })
        })
        .count();
    assert_eq!((allowed, locked), (5, 15), "{decisions:?}");
    assert_eq!(failures(attempts, "ana").await, Some(5));
}

/// An attempt on an idle record, while the idle records are forgotten: the
/// record the attempt leaves is never deleted, whichever goes first.
pub async fn forgetting_never_deletes_a_record_renewed_at_the_same_time<
    R: LoginAttemptRepository,
>(
    attempts: &R,
) {
    allowed_attempts(attempts, "ana", 3, now()).await;
    let later = after(policy().forget_after);
    let ana = username("ana");

    let (renewed, forgotten) = futures::join!(
        attempts.register_attempt(&ana, later, policy()),
        attempts.forget_idle(later, policy()),
    );
    assert_eq!(renewed, Ok(AttemptDecision::Allowed));
    forgotten.unwrap();

    let record = attempts.find(&username("ana")).await.unwrap();
    let record = record.expect("the renewed record was deleted");
    assert_eq!(record.failures(), 1);
    assert_eq!(record.last_attempt_at(), later);
}
