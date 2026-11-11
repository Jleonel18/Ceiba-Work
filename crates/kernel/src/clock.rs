use std::fmt;

use time::UtcDateTime;
use time::format_description::well_known::Rfc3339;

const NANOS_PER_MILLI: i128 = 1_000_000;

/// An instant in time, always in UTC and with millisecond precision.
///
/// It is an absolute instant, so it means the same on every machine whatever
/// its time zone. Time zones only matter when showing it to a person, and
/// that is the job of the user interface.
///
/// Milliseconds are the precision of a UUID version 7 and survive a round
/// trip through both storage engines unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(UtcDateTime);

/// The value is not an instant this type can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTimestamp;

impl Timestamp {
    /// 1970-01-01T00:00:00Z.
    pub const UNIX_EPOCH: Self = Self(UtcDateTime::UNIX_EPOCH);

    /// From milliseconds since [`Self::UNIX_EPOCH`].
    pub fn from_unix_millis(millis: i64) -> Result<Self, InvalidTimestamp> {
        UtcDateTime::from_unix_timestamp_nanos(i128::from(millis) * NANOS_PER_MILLI)
            .map(Self)
            .map_err(|_| InvalidTimestamp)
    }

    /// Milliseconds since [`Self::UNIX_EPOCH`].
    pub fn as_unix_millis(self) -> i64 {
        let millis = self.0.unix_timestamp_nanos().div_euclid(NANOS_PER_MILLI);
        // Every date `time` can hold fits; the fallback is unreachable.
        i64::try_from(millis).unwrap_or(i64::MAX)
    }

    /// Reads an RFC 3339 text such as `2026-11-10T15:00:00Z`. A text with
    /// another offset is converted to UTC; anything below the millisecond is
    /// dropped.
    pub fn parse_rfc3339(text: &str) -> Result<Self, InvalidTimestamp> {
        let parsed = UtcDateTime::parse(text, &Rfc3339).map_err(|_| InvalidTimestamp)?;
        Ok(Self::truncated(parsed))
    }

    /// The instant `duration` later, or the latest instant this type can hold
    /// if that is beyond it.
    pub fn saturating_add(self, duration: std::time::Duration) -> Self {
        let duration = time::Duration::try_from(duration).unwrap_or(time::Duration::MAX);
        Self::truncated(self.0.saturating_add(duration))
    }

    /// The date and time, for adapters that talk to a database or format it.
    pub fn as_utc_date_time(self) -> UtcDateTime {
        self.0
    }

    fn truncated(instant: UtcDateTime) -> Self {
        let millisecond = instant.millisecond();
        Self(instant.replace_millisecond(millisecond).unwrap_or(instant))
    }
}

/// Writes the instant as RFC 3339, always with the `Z` suffix.
impl fmt::Display for Timestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.0.format(&Rfc3339).map_err(|_| fmt::Error)?;
        formatter.write_str(&text)
    }
}

/// Source of the current time. Use cases ask a clock instead of the operating
/// system so tests can fix the time.
pub trait Clock {
    fn now(&self) -> Timestamp;
}

/// The clock of the operating system.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        // The system clock counts in UTC: the time zone configured in the
        // machine does not affect it.
        Timestamp::truncated(UtcDateTime::now())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn reads_and_writes_rfc_3339() {
        let instant = Timestamp::parse_rfc3339("2026-11-10T15:00:00Z").unwrap();
        assert_eq!(instant.as_unix_millis(), 1_794_322_800_000);
        assert_eq!(instant.to_string(), "2026-11-10T15:00:00Z");
        assert_eq!(Timestamp::parse_rfc3339("mañana"), Err(InvalidTimestamp));
    }

    #[test]
    fn the_same_instant_in_another_time_zone_is_the_same_timestamp() {
        let in_utc = Timestamp::parse_rfc3339("2026-11-10T15:00:00Z").unwrap();
        let in_guatemala = Timestamp::parse_rfc3339("2026-11-10T09:00:00-06:00").unwrap();
        assert_eq!(in_utc, in_guatemala);
        assert_eq!(in_guatemala.to_string(), "2026-11-10T15:00:00Z");
    }

    #[test]
    fn keeps_milliseconds_and_drops_anything_smaller() {
        let instant = Timestamp::parse_rfc3339("2026-11-10T15:00:00.123456789Z").unwrap();
        assert_eq!(instant.as_unix_millis(), 1_794_322_800_123);
        assert_eq!(
            Timestamp::from_unix_millis(instant.as_unix_millis()),
            Ok(instant)
        );
    }

    #[test]
    fn adds_a_duration() {
        let start = Timestamp::parse_rfc3339("2026-11-10T15:00:00.120Z").unwrap();
        let later = start.saturating_add(std::time::Duration::from_secs(30 * 24 * 60 * 60));
        assert_eq!(later.to_string(), "2026-12-10T15:00:00.12Z");
        assert!(start.saturating_add(std::time::Duration::MAX) > later);
    }

    #[test]
    fn system_clock_is_after_2026_and_has_millisecond_precision() {
        let now = SystemClock.now();
        assert!(now > Timestamp::parse_rfc3339("2026-01-01T00:00:00Z").unwrap());
        assert_eq!(Timestamp::from_unix_millis(now.as_unix_millis()), Ok(now));
    }
}
