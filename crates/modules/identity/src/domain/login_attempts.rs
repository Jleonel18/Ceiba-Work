//! Limit on login attempts per account (E1-11): after a few unsuccessful
//! attempts in a row, the next ones wait, longer each time, so nobody guesses
//! a password by trying.
//!
//! The record is kept per [`Username`] as typed, whether or not an account
//! has it: a username with no account gets the same answers, so the limit
//! never tells who has an account.
//!
//! These counters emit no domain event, unlike every other change of state.
//! The event log is append-only, and an attacker hammering the login could
//! grow it without bound. The counter is a guard, like the standing copy of
//! the projects module, not business state: nothing reads its history.

use std::time::Duration;

use ceiba_kernel::Timestamp;

use super::account::Username;

/// How many attempts are allowed and how long the waits are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoginThrottlePolicy {
    /// Consecutive attempts allowed before the first wait.
    pub threshold: u32,
    /// The wait after the attempt that reaches the threshold. Each attempt
    /// more doubles it.
    pub first_wait: Duration,
    /// The longest wait. The wait is never permanent: a lock that never
    /// ended would let anybody shut an account out.
    pub max_wait: Duration,
    /// Time without attempts after which the count starts again from zero.
    pub forget_after: Duration,
}

impl LoginThrottlePolicy {
    /// 5 attempts, then 1 minute, doubling up to 15 minutes; an hour without
    /// attempts forgets them (E1-11).
    pub const fn standard() -> Self {
        Self {
            threshold: 5,
            first_wait: Duration::from_secs(60),
            max_wait: Duration::from_secs(15 * 60),
            forget_after: Duration::from_secs(60 * 60),
        }
    }

    /// The wait after the attempt number `failures`, which has reached the
    /// threshold: `first_wait` doubled once per attempt beyond it, at most
    /// `max_wait`. It never overflows, whatever `failures` is.
    fn wait_after(self, failures: u32) -> Duration {
        let doublings = failures.saturating_sub(self.threshold);
        2_u32
            .checked_pow(doublings)
            .and_then(|factor| self.first_wait.checked_mul(factor))
            .map_or(self.max_wait, |wait| wait.min(self.max_wait))
    }
}

impl Default for LoginThrottlePolicy {
    fn default() -> Self {
        Self::standard()
    }
}

/// Whether a login attempt may go on to check the password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptDecision {
    Allowed,
    /// Too many attempts: none is checked until `until`.
    Locked {
        until: Timestamp,
    },
}

/// A count of consecutive login attempts that did not end in the right
/// password, and the wait it imposes: the rule of E1-11, shared by the
/// record of each username ([`LoginAttempts`]) and the own count of each
/// known device (`KnownDevice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttemptCounter {
    /// Attempts counted in a row: every attempt is counted before its
    /// password is checked.
    failures: u32,
    last_attempt_at: Timestamp,
    /// Until when no attempt is checked, if the threshold was reached.
    locked_until: Option<Timestamp>,
}

impl AttemptCounter {
    /// Counts an attempt at `now`, given the previous count, and answers
    /// whether it may go on together with the count to store (`None` when
    /// nothing changes).
    ///
    /// - While locked, the attempt is refused and changes nothing: it neither
    ///   counts nor makes the wait longer.
    /// - Otherwise it is counted before the password is checked, so the
    ///   check cannot be raced: one more than the previous count, or the
    ///   first one if the previous attempt was `forget_after` ago or more.
    ///   Reaching the threshold locks the next attempts; this one is still
    ///   allowed.
    pub fn register(
        previous: Option<&AttemptCounter>,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> (AttemptDecision, Option<AttemptCounter>) {
        if let Some(until) = previous.and_then(|previous| previous.locked_at(now)) {
            return (AttemptDecision::Locked { until }, None);
        }
        let failures = match previous {
            Some(previous) if !previous.forgotten_at(now, policy) => {
                previous.failures.saturating_add(1)
            }
            _ => 1,
        };
        let locked_until =
            (failures >= policy.threshold).then(|| now.saturating_add(policy.wait_after(failures)));
        let counter = Self {
            failures,
            last_attempt_at: now,
            locked_until,
        };
        (AttemptDecision::Allowed, Some(counter))
    }

    /// Rebuilds a count from stored data.
    pub fn restore(
        failures: u32,
        last_attempt_at: Timestamp,
        locked_until: Option<Timestamp>,
    ) -> Self {
        Self {
            failures,
            last_attempt_at,
            locked_until,
        }
    }

    /// Whether the count no longer matters at `now`: it is not locked and
    /// its last attempt is old enough to be forgotten.
    pub fn is_idle(&self, now: Timestamp, policy: LoginThrottlePolicy) -> bool {
        self.locked_at(now).is_none() && self.forgotten_at(now, policy)
    }

    /// The end of the wait, if `now` is still within it.
    pub fn locked_at(&self, now: Timestamp) -> Option<Timestamp> {
        self.locked_until.filter(|until| *until > now)
    }

    /// The last attempt was `forget_after` ago or more.
    fn forgotten_at(&self, now: Timestamp, policy: LoginThrottlePolicy) -> bool {
        self.last_attempt_at.saturating_add(policy.forget_after) <= now
    }

    pub fn failures(&self) -> u32 {
        self.failures
    }

    pub fn last_attempt_at(&self) -> Timestamp {
        self.last_attempt_at
    }

    pub fn locked_until(&self) -> Option<Timestamp> {
        self.locked_until
    }
}

/// The consecutive login attempts of one username that did not end in the
/// right password. Entering it forgets the record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginAttempts {
    username: Username,
    counter: AttemptCounter,
}

impl LoginAttempts {
    /// The rule of E1-11 ([`AttemptCounter::register`]) applied to the
    /// record of `username`: counts an attempt at `now`, given the stored
    /// record, and answers whether it may go on together with the record to
    /// store (`None` when nothing changes).
    pub fn register(
        previous: Option<&LoginAttempts>,
        username: &Username,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> (AttemptDecision, Option<LoginAttempts>) {
        let (decision, counter) =
            AttemptCounter::register(previous.map(|previous| &previous.counter), now, policy);
        let record = counter.map(|counter| Self {
            username: username.clone(),
            counter,
        });
        (decision, record)
    }

    /// Rebuilds a record from stored data.
    pub fn restore(
        username: Username,
        failures: u32,
        last_attempt_at: Timestamp,
        locked_until: Option<Timestamp>,
    ) -> Self {
        Self {
            username,
            counter: AttemptCounter::restore(failures, last_attempt_at, locked_until),
        }
    }

    /// Whether the record no longer matters at `now`: it is not locked and
    /// its last attempt is old enough to be forgotten. It can be deleted.
    pub fn is_idle(&self, now: Timestamp, policy: LoginThrottlePolicy) -> bool {
        self.counter.is_idle(now, policy)
    }

    /// The end of the wait, if `now` is still within it.
    pub fn locked_at(&self, now: Timestamp) -> Option<Timestamp> {
        self.counter.locked_at(now)
    }

    pub fn username(&self) -> &Username {
        &self.username
    }

    pub fn failures(&self) -> u32 {
        self.counter.failures()
    }

    pub fn last_attempt_at(&self) -> Timestamp {
        self.counter.last_attempt_at()
    }

    pub fn locked_until(&self) -> Option<Timestamp> {
        self.counter.locked_until()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn start() -> Timestamp {
        at("2026-11-16T15:00:00Z")
    }

    fn ana() -> Username {
        Username::new("ana").unwrap()
    }

    fn policy() -> LoginThrottlePolicy {
        LoginThrottlePolicy::standard()
    }

    /// Registers an attempt on `record` as storage would: the new record
    /// replaces it when there is one.
    fn attempt(record: &mut Option<LoginAttempts>, now: Timestamp) -> AttemptDecision {
        let (decision, stored) = LoginAttempts::register(record.as_ref(), &ana(), now, policy());
        if stored.is_some() {
            *record = stored;
        }
        decision
    }

    fn attempts(times: u32, now: Timestamp) -> Option<LoginAttempts> {
        let mut record = None;
        for _ in 0..times {
            assert_eq!(attempt(&mut record, now), AttemptDecision::Allowed);
        }
        record
    }

    #[test]
    fn the_standard_policy_is_the_default() {
        let standard = LoginThrottlePolicy::standard();
        assert_eq!(LoginThrottlePolicy::default(), standard);
        assert_eq!(standard.threshold, 5);
        assert_eq!(standard.first_wait, MINUTE);
        assert_eq!(standard.max_wait, 15 * MINUTE);
        assert_eq!(standard.forget_after, 60 * MINUTE);
    }

    #[test]
    fn the_first_attempt_starts_the_count() {
        let (decision, record) = LoginAttempts::register(None, &ana(), start(), policy());
        assert_eq!(decision, AttemptDecision::Allowed);
        let record = record.unwrap();
        assert_eq!(record.username(), &ana());
        assert_eq!(record.failures(), 1);
        assert_eq!(record.last_attempt_at(), start());
        assert_eq!(record.locked_until(), None);
    }

    #[test]
    fn attempts_below_the_threshold_are_counted_and_allowed() {
        let record = attempts(4, start()).unwrap();
        assert_eq!(record.failures(), 4);
        assert_eq!(record.locked_until(), None);
    }

    #[test]
    fn the_attempt_that_reaches_the_threshold_is_allowed_and_locks_the_next() {
        let mut record = attempts(5, start());
        let locked = record.clone().unwrap();
        assert_eq!(locked.failures(), 5);
        assert_eq!(locked.locked_until(), Some(at("2026-11-16T15:01:00Z")));

        assert_eq!(
            attempt(&mut record, start()),
            AttemptDecision::Locked {
                until: at("2026-11-16T15:01:00Z")
            }
        );
    }

    #[test]
    fn attempts_while_locked_change_nothing() {
        let record = attempts(5, start()).unwrap();
        let later = start().saturating_add(Duration::from_secs(30));
        let (decision, stored) = LoginAttempts::register(Some(&record), &ana(), later, policy());
        assert_eq!(
            decision,
            AttemptDecision::Locked {
                until: at("2026-11-16T15:01:00Z")
            }
        );
        assert_eq!(stored, None);
    }

    #[test]
    fn the_lock_ends_exactly_at_its_end() {
        let mut record = attempts(5, start());
        let end = at("2026-11-16T15:01:00Z");
        assert!(record.as_ref().unwrap().locked_at(end).is_none());
        assert_eq!(attempt(&mut record, end), AttemptDecision::Allowed);
        let record = record.unwrap();
        assert_eq!(record.failures(), 6);
        assert_eq!(record.locked_until(), Some(at("2026-11-16T15:03:00Z")));
    }

    #[test]
    fn each_attempt_more_doubles_the_wait_up_to_the_maximum() {
        let mut record = attempts(4, start());
        let mut now = start();
        let mut waits = Vec::new();
        for _ in 0..8 {
            assert_eq!(attempt(&mut record, now), AttemptDecision::Allowed);
            let until = record.as_ref().unwrap().locked_until().unwrap();
            waits.push((until.as_unix_millis() - now.as_unix_millis()) / 60_000);
            now = until;
        }
        assert_eq!(waits, [1, 2, 4, 8, 15, 15, 15, 15]);
    }

    #[test]
    fn huge_counts_neither_overflow_nor_panic() {
        let near_the_end = LoginAttempts::restore(ana(), u32::MAX - 1, start(), None);
        let (decision, record) =
            LoginAttempts::register(Some(&near_the_end), &ana(), start(), policy());
        assert_eq!(decision, AttemptDecision::Allowed);
        let record = record.unwrap();
        assert_eq!(record.failures(), u32::MAX);
        assert_eq!(
            record.locked_until(),
            Some(start().saturating_add(15 * MINUTE))
        );

        // The count saturates instead of wrapping back to zero.
        let (_, record) =
            LoginAttempts::register(Some(&record), &ana(), at("2026-11-16T15:15:00Z"), policy());
        assert_eq!(record.unwrap().failures(), u32::MAX);

        for failures in [5, 36, 37, 64, 1_000, u32::MAX] {
            assert!(policy().wait_after(failures) <= 15 * MINUTE);
        }
        let generous = LoginThrottlePolicy {
            first_wait: Duration::MAX,
            max_wait: Duration::MAX,
            ..policy()
        };
        assert_eq!(generous.wait_after(6), Duration::MAX);
        let record = LoginAttempts::restore(ana(), 9, start(), None);
        let (_, record) = LoginAttempts::register(Some(&record), &ana(), start(), generous);
        assert!(record.unwrap().locked_until().unwrap() > start());
    }

    #[test]
    fn an_hour_without_attempts_starts_the_count_again() {
        let mut record = attempts(4, start());
        let almost = start().saturating_add(60 * MINUTE - Duration::from_millis(1));
        assert_eq!(attempt(&mut record, almost), AttemptDecision::Allowed);
        assert_eq!(record.as_ref().unwrap().failures(), 5);

        let mut record = attempts(4, start());
        let hour_later = start().saturating_add(60 * MINUTE);
        assert_eq!(attempt(&mut record, hour_later), AttemptDecision::Allowed);
        let record = record.unwrap();
        assert_eq!(record.failures(), 1);
        assert_eq!(record.last_attempt_at(), hour_later);
        assert_eq!(record.locked_until(), None);
    }

    #[test]
    fn a_record_is_idle_once_unlocked_and_forgotten() {
        let record = attempts(2, start()).unwrap();
        assert!(!record.is_idle(start().saturating_add(59 * MINUTE), policy()));
        assert!(record.is_idle(start().saturating_add(60 * MINUTE), policy()));

        // A lock longer than the time to forget keeps the record.
        let patient = LoginThrottlePolicy {
            first_wait: 120 * MINUTE,
            max_wait: 120 * MINUTE,
            ..policy()
        };
        let locked = LoginAttempts::restore(
            ana(),
            5,
            start(),
            Some(start().saturating_add(120 * MINUTE)),
        );
        assert!(!locked.is_idle(start().saturating_add(90 * MINUTE), patient));
        assert!(locked.is_idle(start().saturating_add(120 * MINUTE), patient));
    }
}
