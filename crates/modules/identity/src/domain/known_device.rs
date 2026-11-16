//! Known devices (E1-11): the browsers where a person logged in with the
//! right password, OWASP's device cookie.
//!
//! The limit on login attempts per username lets anyone who knows a username
//! keep it waiting, failing once each time a wait ends. A known device has
//! its own count of attempts, with the same rule, so the anonymous failures
//! never make the person wait on the devices they already used.
//!
//! The mark of a device never logs anybody in: the password is always
//! checked. It only chooses which count an attempt goes to.

use std::time::Duration;

use ceiba_kernel::{Id, Timestamp};

use super::account::AccountId;
use super::events::IdentityEvent;
use super::login_attempts::{AttemptCounter, AttemptDecision, LoginThrottlePolicy};
use super::session::SessionTokenHash;

/// Identifier of a [`KnownDevice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KnownDeviceId(Id);

impl KnownDeviceId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// A device where the account logged in with the right password. The
/// device keeps a secret mark, as a session keeps its token; only the hash
/// of the mark is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownDevice {
    id: KnownDeviceId,
    account_id: AccountId,
    token_hash: SessionTokenHash,
    /// The attempts made from this device, apart from those of its
    /// username. `None` after the right password, or before any attempt.
    attempts: Option<AttemptCounter>,
    created_at: Timestamp,
    last_used_at: Timestamp,
}

impl KnownDevice {
    /// A device stops being known when it goes this long without the right
    /// password being entered from it.
    pub const UNUSED_LIFETIME: Duration = Duration::from_secs(365 * 24 * 60 * 60);

    /// The most devices an account keeps: logging in from one more forgets
    /// the least recently used. Keeps the storage bounded, whoever logs in.
    pub const MAX_PER_ACCOUNT: usize = 20;

    /// A device where the account just logged in, and the event that
    /// announces it.
    pub fn add(
        id: KnownDeviceId,
        event_id: Id,
        account_id: AccountId,
        token_hash: SessionTokenHash,
        now: Timestamp,
    ) -> (Self, IdentityEvent) {
        let device = Self {
            id,
            account_id,
            token_hash,
            attempts: None,
            created_at: now,
            last_used_at: now,
        };
        let event = IdentityEvent::KnownDeviceAdded {
            event_id,
            device_id: id,
            account_id,
            occurred_at: now,
        };
        (device, event)
    }

    /// Rebuilds a device from stored data. It emits no event.
    pub fn restore(
        id: KnownDeviceId,
        account_id: AccountId,
        token_hash: SessionTokenHash,
        attempts: Option<AttemptCounter>,
        created_at: Timestamp,
        last_used_at: Timestamp,
    ) -> Self {
        Self {
            id,
            account_id,
            token_hash,
            attempts,
            created_at,
            last_used_at,
        }
    }

    /// Whether the device is still known at `now`: it was used less than
    /// [`Self::UNUSED_LIFETIME`] ago.
    pub fn is_valid_at(&self, now: Timestamp) -> bool {
        now < self.last_used_at.saturating_add(Self::UNUSED_LIFETIME)
    }

    /// The rule of E1-11 ([`AttemptCounter::register`]) on the device's own
    /// count: counts an attempt from it at `now` and answers whether it may
    /// go on. While locked nothing changes.
    pub fn register_attempt(
        &mut self,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> AttemptDecision {
        let (decision, counter) = AttemptCounter::register(self.attempts.as_ref(), now, policy);
        if counter.is_some() {
            self.attempts = counter;
        }
        decision
    }

    /// The right password was entered from the device at `now`: its count
    /// starts again and it stays known for another
    /// [`Self::UNUSED_LIFETIME`]. The last use never goes back, so an older
    /// login finishing late does not shorten it.
    ///
    /// No event: like the counts of attempts (D28), this is the guard's
    /// bookkeeping, and the login itself is announced by `SessionStarted`.
    pub fn used_at(&mut self, now: Timestamp) {
        self.attempts = None;
        self.last_used_at = self.last_used_at.max(now);
    }

    /// The device is forgotten: its mark no longer counts apart. The event
    /// that announces it; deleting it is up to the storage.
    pub fn forget(&self, event_id: Id, now: Timestamp) -> IdentityEvent {
        IdentityEvent::KnownDeviceForgotten {
            event_id,
            device_id: self.id,
            account_id: self.account_id,
            occurred_at: now,
        }
    }

    /// Of the devices of one account, those beyond
    /// [`Self::MAX_PER_ACCOUNT`]: the least recently used ones, the oldest
    /// first among those used at the same instant.
    pub fn beyond_the_maximum(devices: &[KnownDevice]) -> Vec<KnownDeviceId> {
        let mut newest_first: Vec<&KnownDevice> = devices.iter().collect();
        newest_first.sort_by(|a, b| {
            (b.last_used_at, b.created_at, b.id).cmp(&(a.last_used_at, a.created_at, a.id))
        });
        newest_first
            .into_iter()
            .skip(Self::MAX_PER_ACCOUNT)
            .map(KnownDevice::id)
            .collect()
    }

    pub fn id(&self) -> KnownDeviceId {
        self.id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    pub fn token_hash(&self) -> &SessionTokenHash {
        &self.token_hash
    }

    pub fn attempts(&self) -> Option<&AttemptCounter> {
        self.attempts.as_ref()
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn last_used_at(&self) -> Timestamp {
        self.last_used_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);
    const MINUTE: Duration = Duration::from_secs(60);

    fn start() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-16T15:00:00Z").unwrap()
    }

    fn device_at(now: Timestamp) -> KnownDevice {
        let (device, _) = KnownDevice::add(
            KnownDeviceId::new(Id::new_v7(now)),
            Id::new_v7(now),
            AccountId::new(Id::new_v7(start())),
            SessionTokenHash::new("hash"),
            now,
        );
        device
    }

    #[test]
    fn adding_a_device_announces_it() {
        let account_id = AccountId::new(Id::new_v7(start()));
        let id = KnownDeviceId::new(Id::new_v7(start()));
        let event_id = Id::new_v7(start());
        let (device, event) = KnownDevice::add(
            id,
            event_id,
            account_id,
            SessionTokenHash::new("hash"),
            start(),
        );
        assert_eq!(device.id(), id);
        assert_eq!(device.account_id(), account_id);
        assert_eq!(device.token_hash().as_str(), "hash");
        assert_eq!(device.attempts(), None);
        assert_eq!(device.created_at(), start());
        assert_eq!(device.last_used_at(), start());
        assert_eq!(
            event,
            IdentityEvent::KnownDeviceAdded {
                event_id,
                device_id: id,
                account_id,
                occurred_at: start(),
            }
        );
        assert_eq!(event.name(), "KnownDeviceAdded");
    }

    #[test]
    fn a_device_is_known_for_a_year_after_its_last_use() {
        let mut device = device_at(start());
        let year = start().saturating_add(KnownDevice::UNUSED_LIFETIME);
        let almost = KnownDevice::UNUSED_LIFETIME - Duration::from_millis(1);
        assert!(device.is_valid_at(start().saturating_add(almost)));
        assert!(!device.is_valid_at(year));

        // Using it pushes the end further away.
        device.used_at(start().saturating_add(100 * DAY));
        assert!(device.is_valid_at(year));
        assert!(!device.is_valid_at(start().saturating_add(465 * DAY)));
    }

    #[test]
    fn a_device_counts_its_own_attempts_with_the_rule_of_the_usernames() {
        let mut device = device_at(start());
        let policy = LoginThrottlePolicy::standard();
        for _ in 0..5 {
            assert_eq!(
                device.register_attempt(start(), policy),
                AttemptDecision::Allowed
            );
        }
        let until = start().saturating_add(MINUTE);
        assert_eq!(device.attempts().unwrap().failures(), 5);
        assert_eq!(
            device.register_attempt(start(), policy),
            AttemptDecision::Locked { until }
        );
        // While locked nothing changes.
        assert_eq!(device.attempts().unwrap().failures(), 5);
        assert_eq!(device.attempts().unwrap().locked_until(), Some(until));
    }

    #[test]
    fn using_a_device_starts_its_count_again_and_never_goes_back() {
        let mut device = device_at(start());
        let policy = LoginThrottlePolicy::standard();
        device.register_attempt(start(), policy);
        let later = start().saturating_add(DAY);
        device.used_at(later);
        assert_eq!(device.attempts(), None);
        assert_eq!(device.last_used_at(), later);

        device.used_at(start());
        assert_eq!(device.last_used_at(), later);
    }

    #[test]
    fn forgetting_a_device_announces_it() {
        let device = device_at(start());
        let event_id = Id::new_v7(start());
        let later = start().saturating_add(DAY);
        assert_eq!(
            device.forget(event_id, later),
            IdentityEvent::KnownDeviceForgotten {
                event_id,
                device_id: device.id(),
                account_id: device.account_id(),
                occurred_at: later,
            }
        );
    }

    #[test]
    fn beyond_the_maximum_are_the_least_recently_used() {
        let devices: Vec<KnownDevice> = (0..23_u32)
            .map(|day| device_at(start().saturating_add(DAY * day)))
            .collect();
        let mut devices = devices;
        // The oldest one was used last: it stays.
        devices[0].used_at(start().saturating_add(DAY * 30));

        let beyond = KnownDevice::beyond_the_maximum(&devices);
        assert_eq!(
            beyond,
            vec![devices[3].id(), devices[2].id(), devices[1].id()]
        );
        assert!(KnownDevice::beyond_the_maximum(&devices[..20]).is_empty());
    }
}
