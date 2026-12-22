//! How a known device is stored and read back, shared by both engines.

use std::time::Duration;

use ceiba_identity::application::ports::StorageError;
use ceiba_identity::domain::{
    AccountId, AttemptCounter, KnownDevice, KnownDeviceId, SessionTokenHash,
};
use ceiba_kernel::{Id, Timestamp};

use crate::error::storage_error;
use crate::login_attempt_row::failures_to_column;

fn id(text: &str, what: &str) -> Result<Id, StorageError> {
    text.parse()
        .map_err(|_| storage_error(format!("stored {what} {text:?} is not a UUID")))
}

/// The three columns of the device's own count: all empty when it has none.
pub(crate) struct CounterColumns {
    pub failures: Option<i64>,
    pub last_attempt_at: Option<Timestamp>,
    pub locked_until: Option<Timestamp>,
}

pub(crate) fn counter_to_columns(counter: Option<&AttemptCounter>) -> CounterColumns {
    CounterColumns {
        failures: counter.map(|counter| failures_to_column(counter.failures())),
        last_attempt_at: counter.map(AttemptCounter::last_attempt_at),
        locked_until: counter.and_then(AttemptCounter::locked_until),
    }
}

/// Rebuilds a device from the values of its row. A count that the domain
/// cannot hold, or only half of one, is a storage error, never a truncated
/// value nor a count made up.
pub(crate) fn known_device_from_columns(
    device_id: &str,
    account_id: &str,
    token_hash: String,
    counter: CounterColumns,
    created_at: Timestamp,
    last_used_at: Timestamp,
) -> Result<KnownDevice, StorageError> {
    let attempts = match counter {
        CounterColumns {
            failures: None,
            last_attempt_at: None,
            locked_until: None,
        } => None,
        CounterColumns {
            failures: Some(failures),
            last_attempt_at: Some(last_attempt_at),
            locked_until,
        } => {
            let failures = u32::try_from(failures).map_err(|_| {
                storage_error(format!(
                    "stored count of attempts {failures} is out of range"
                ))
            })?;
            Some(AttemptCounter::restore(
                failures,
                last_attempt_at,
                locked_until,
            ))
        }
        _ => {
            return Err(storage_error(format!(
                "stored count of attempts of device {device_id} is incomplete"
            )));
        }
    };
    Ok(KnownDevice::restore(
        KnownDeviceId::new(id(device_id, "known device id")?),
        AccountId::new(id(account_id, "account id")?),
        SessionTokenHash::new(token_hash),
        attempts,
        created_at,
        last_used_at,
    ))
}

/// The latest last use a device can have and still be forgotten as unused
/// at `now`, or `None` when no device can be.
///
/// It mirrors [`KnownDevice::is_valid_at`]: a device is no longer valid when
/// `last_used_at + UNUSED_LIFETIME <= now`, where the sum is truncated to the
/// millisecond and saturates at the latest instant. With instants in whole
/// milliseconds that is `last_used_at <= now - floor(UNUSED_LIFETIME)`,
/// except at the latest instant, where every sum saturates to `now`.
/// Computed here, in Rust, so neither engine does date arithmetic of its own.
pub(crate) fn unused_cutoff(now: Timestamp) -> Option<Timestamp> {
    cutoff(now, KnownDevice::UNUSED_LIFETIME)
}

/// The instant `lifetime` before `now`: what ended or was last used then, or
/// before, is old enough to be deleted. `None` when nothing can be.
pub(crate) fn cutoff(now: Timestamp, lifetime: Duration) -> Option<Timestamp> {
    if now.saturating_add(Duration::from_millis(1)) == now {
        // The latest instant: every device is old enough.
        return Some(now);
    }
    let lifetime = i64::try_from(lifetime.as_millis()).ok()?;
    let cutoff = now.as_unix_millis().checked_sub(lifetime)?;
    // Before the earliest instant: no device was used that long ago.
    Timestamp::from_unix_millis(cutoff).ok()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    const DEVICE: &str = "01937a4c-0000-7000-8000-000000000001";
    const ACCOUNT: &str = "01937a4c-0000-7000-8000-000000000002";

    fn device_used_at(last_used_at: Timestamp) -> KnownDevice {
        known_device_from_columns(
            DEVICE,
            ACCOUNT,
            "hash".to_owned(),
            counter_to_columns(None),
            last_used_at,
            last_used_at,
        )
        .unwrap()
    }

    /// What the cutoff says about a device last used at `last`.
    fn forgotten_by_cutoff(last: Timestamp, now: Timestamp) -> bool {
        unused_cutoff(now).is_some_and(|cutoff| last <= cutoff)
    }

    #[test]
    fn the_cutoff_agrees_with_the_domain_around_the_boundary() {
        let now = at("2026-11-16T16:00:00.123Z");
        let lifetime = i64::try_from(KnownDevice::UNUSED_LIFETIME.as_millis()).unwrap();
        for offset in [-2_i64, -1, 0, 1, 2] {
            let last =
                Timestamp::from_unix_millis(now.as_unix_millis() - lifetime + offset).unwrap();
            assert_eq!(
                forgotten_by_cutoff(last, now),
                !device_used_at(last).is_valid_at(now),
                "{offset}"
            );
        }
        // Exactly a lifetime after its last use it is forgotten; a
        // millisecond before, it is kept.
        let last = Timestamp::from_unix_millis(now.as_unix_millis() - lifetime).unwrap();
        assert!(forgotten_by_cutoff(last, now));
        let last = Timestamp::from_unix_millis(now.as_unix_millis() - lifetime + 1).unwrap();
        assert!(!forgotten_by_cutoff(last, now));
    }

    #[test]
    fn at_the_latest_instant_every_device_is_old_enough() {
        let latest = Timestamp::UNIX_EPOCH.saturating_add(Duration::MAX);
        assert!(!device_used_at(latest).is_valid_at(latest));
        assert!(forgotten_by_cutoff(latest, latest));
    }

    #[test]
    fn near_the_earliest_instant_no_device_is_old_enough() {
        let earliest = Timestamp::from_unix_millis(-377_705_116_800_000).unwrap();
        assert!(device_used_at(earliest).is_valid_at(earliest));
        assert_eq!(unused_cutoff(earliest), None);
    }

    #[test]
    fn a_count_is_stored_whole_or_not_at_all() {
        let now = at("2026-11-16T16:00:00Z");
        let counter = AttemptCounter::restore(5, now, Some(now));
        let columns = counter_to_columns(Some(&counter));
        assert_eq!(columns.failures, Some(5));
        assert_eq!(columns.last_attempt_at, Some(now));
        assert_eq!(columns.locked_until, Some(now));
        let device =
            known_device_from_columns(DEVICE, ACCOUNT, "hash".to_owned(), columns, now, now)
                .unwrap();
        assert_eq!(device.attempts(), Some(&counter));

        let none = counter_to_columns(None);
        assert!(none.failures.is_none() && none.last_attempt_at.is_none());
        assert!(none.locked_until.is_none());
    }

    #[test]
    fn a_count_out_of_range_or_incomplete_is_an_error() {
        let now = at("2026-11-16T16:00:00Z");
        let read = |failures: Option<i64>, last: Option<Timestamp>, locked: Option<Timestamp>| {
            known_device_from_columns(
                DEVICE,
                ACCOUNT,
                "hash".to_owned(),
                CounterColumns {
                    failures,
                    last_attempt_at: last,
                    locked_until: locked,
                },
                now,
                now,
            )
        };
        assert!(read(Some(-1), Some(now), None).is_err());
        assert!(read(Some(i64::from(u32::MAX) + 1), Some(now), None).is_err());
        let device = read(Some(i64::from(u32::MAX)), Some(now), None).unwrap();
        assert_eq!(device.attempts().unwrap().failures(), u32::MAX);
        assert!(read(Some(1), None, None).is_err());
        assert!(read(None, Some(now), None).is_err());
        assert!(read(None, None, Some(now)).is_err());
    }

    #[test]
    fn identifiers_that_are_not_uuids_are_an_error() {
        let now = at("2026-11-16T16:00:00Z");
        let columns = || counter_to_columns(None);
        assert!(
            known_device_from_columns("x", ACCOUNT, "h".to_owned(), columns(), now, now).is_err()
        );
        assert!(
            known_device_from_columns(DEVICE, "x", "h".to_owned(), columns(), now, now).is_err()
        );
    }
}
