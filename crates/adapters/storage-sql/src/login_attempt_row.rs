//! How the login attempts of a username are stored and read back, shared by
//! both engines.

use std::time::Duration;

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{LoginAttempts, LoginThrottlePolicy, Username};
use ceiba_kernel::Timestamp;

use crate::error::storage_error;

/// The count as stored: both engines keep it in a 64-bit integer, where every
/// `u32` fits.
pub(crate) fn failures_to_column(failures: u32) -> i64 {
    i64::from(failures)
}

/// Rebuilds a record from the values of its row. A username or a count that
/// the domain cannot hold is a storage error, never a truncated value.
pub(crate) fn login_attempts_from_columns(
    username: &str,
    failures: i64,
    last_attempt_at: Timestamp,
    locked_until: Option<Timestamp>,
) -> Result<LoginAttempts, StorageError> {
    // The username is never written: it would reach the logs (D64).
    let username = Username::new(username)
        .map_err(|_| storage_error("a stored username of the login attempts is not valid"))?;
    let failures = u32::try_from(failures).map_err(|_| {
        storage_error(format!(
            "stored count of attempts {failures} is out of range"
        ))
    })?;
    Ok(LoginAttempts::restore(
        username,
        failures,
        last_attempt_at,
        locked_until,
    ))
}

/// The latest last attempt a record can have and still be forgotten at
/// `now`, or `None` when no record can be.
///
/// It mirrors the half of [`LoginAttempts::is_idle`] about time:
/// `last_attempt_at + forget_after <= now`, where the sum is truncated to the
/// millisecond and saturates at the latest instant. With instants in whole
/// milliseconds that is `last_attempt_at <= now - floor(forget_after)`, except
/// at the latest instant, where every sum saturates to `now`. Computed here,
/// in Rust, so neither engine does date arithmetic of its own.
pub(crate) fn forget_cutoff(now: Timestamp, policy: LoginThrottlePolicy) -> Option<Timestamp> {
    if now.saturating_add(Duration::from_millis(1)) == now {
        // The latest instant: every last attempt is old enough.
        return Some(now);
    }
    let forget_after = i64::try_from(policy.forget_after.as_millis()).ok()?;
    let cutoff = now.as_unix_millis().checked_sub(forget_after)?;
    // Before the earliest instant: no last attempt is that old.
    Timestamp::from_unix_millis(cutoff).ok()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn username() -> Username {
        Username::new("ana").unwrap()
    }

    /// What the cutoff says about a record whose last attempt is `last`.
    fn forgotten_by_cutoff(last: Timestamp, now: Timestamp, policy: LoginThrottlePolicy) -> bool {
        forget_cutoff(now, policy).is_some_and(|cutoff| last <= cutoff)
    }

    #[test]
    fn the_cutoff_agrees_with_the_domain_around_the_boundary() {
        let now = at("2026-11-16T16:00:00.123Z");
        let policies = [
            LoginThrottlePolicy::standard(),
            LoginThrottlePolicy {
                forget_after: Duration::from_micros(60 * 60 * 1_000_000 + 500),
                ..LoginThrottlePolicy::standard()
            },
            LoginThrottlePolicy {
                forget_after: Duration::ZERO,
                ..LoginThrottlePolicy::standard()
            },
            LoginThrottlePolicy {
                forget_after: Duration::MAX,
                ..LoginThrottlePolicy::standard()
            },
        ];
        for policy in policies {
            for offset in [-2_i64, -1, 0, 1, 2] {
                let base = now.as_unix_millis()
                    - i64::try_from(policy.forget_after.as_millis()).unwrap_or(0);
                let Ok(last) = Timestamp::from_unix_millis(base + offset) else {
                    continue;
                };
                let record = LoginAttempts::restore(username(), 3, last, None);
                assert_eq!(
                    forgotten_by_cutoff(last, now, policy),
                    record.is_idle(now, policy),
                    "{policy:?} {offset}"
                );
            }
        }
    }

    #[test]
    fn at_the_latest_instant_every_record_is_old_enough() {
        let latest = Timestamp::UNIX_EPOCH.saturating_add(Duration::MAX);
        let policy = LoginThrottlePolicy::standard();
        let record = LoginAttempts::restore(username(), 3, latest, None);
        assert!(record.is_idle(latest, policy));
        assert!(forgotten_by_cutoff(latest, latest, policy));
    }

    #[test]
    fn a_count_out_of_range_is_an_error() {
        let now = at("2026-11-16T16:00:00Z");
        assert!(login_attempts_from_columns("ana", -1, now, None).is_err());
        assert!(login_attempts_from_columns("ana", i64::from(u32::MAX) + 1, now, None).is_err());
        let record =
            login_attempts_from_columns("ana", i64::from(u32::MAX), now, Some(now)).unwrap();
        assert_eq!(record.failures(), u32::MAX);
        assert!(login_attempts_from_columns("", 1, now, None).is_err());
    }
}
