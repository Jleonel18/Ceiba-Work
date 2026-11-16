//! Contract of [`KnownDeviceRepository`]: what every adapter must do,
//! whatever its storage.
//!
//! Each function is one case and expects empty repositories. A device
//! belongs to an account, so the cases first store the accounts they need,
//! with a membership, through the organization repository of the same
//! storage.
//!
//! The port has no way to read events back, so the cases about events take
//! `stored_event_ids`, as in the session repository contract.

use std::time::Duration;

use ceiba_kernel::{Id, IdGenerator, Timestamp};

use super::seed::store_account;
use crate::application::ports::{KnownDeviceRepository, OrganizationRepository};
use crate::domain::{
    Account, AccountId, AttemptDecision, Email, IdentityEvent, KnownDevice, KnownDeviceId,
    LoginThrottlePolicy, PasswordHash, SessionTokenHash, Username,
};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const MINUTE: Duration = Duration::from_secs(60);

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap()
}

fn after(duration: Duration) -> Timestamp {
    now().saturating_add(duration)
}

fn policy() -> LoginThrottlePolicy {
    LoginThrottlePolicy::standard()
}

/// Fresh identifiers, as the application's generator hands them out.
struct Ids;

impl IdGenerator for Ids {
    fn generate(&self) -> Id {
        Id::new_v7(now())
    }
}

/// Stores a new account, with a membership, and returns its identifier.
async fn account<O: OrganizationRepository>(organizations: &O, username: &str) -> AccountId {
    let (account, _event) = Account::register(
        AccountId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        now(),
    );
    store_account(organizations, &account).await;
    account.id()
}

/// A new device of the account, not saved yet, and the event that adds it.
fn add(account_id: AccountId, token_hash: &str, at: Timestamp) -> (KnownDevice, IdentityEvent) {
    KnownDevice::add(
        KnownDeviceId::new(Id::new_v7(at)),
        Id::new_v7(at),
        account_id,
        SessionTokenHash::new(token_hash),
        at,
    )
}

/// Adds and stores a device, with its event.
async fn stored<R: KnownDeviceRepository>(
    devices: &R,
    account_id: AccountId,
    token_hash: &str,
    at: Timestamp,
) -> KnownDevice {
    let (device, event) = add(account_id, token_hash, at);
    let forgotten = devices.save_new(&device, &[event], &Ids).await.unwrap();
    assert!(forgotten.is_empty(), "{forgotten:?}");
    device
}

async fn find<R: KnownDeviceRepository>(devices: &R, token_hash: &str) -> Option<KnownDevice> {
    devices
        .find_by_token_hash(&SessionTokenHash::new(token_hash))
        .await
        .unwrap()
}

fn sorted(mut ids: Vec<KnownDeviceId>) -> Vec<KnownDeviceId> {
    ids.sort();
    ids
}

async fn ids_of<R: KnownDeviceRepository>(
    devices: &R,
    account_id: AccountId,
) -> Vec<KnownDeviceId> {
    let listed = devices.list_of(account_id).await.unwrap();
    sorted(listed.iter().map(KnownDevice::id).collect())
}

/// The devices whose forgetting the events announce.
fn forgotten_ids(events: &[IdentityEvent]) -> Vec<KnownDeviceId> {
    sorted(
        events
            .iter()
            .map(|event| match event {
                IdentityEvent::KnownDeviceForgotten { device_id, .. } => *device_id,
                other => panic!("not a forgotten device: {other:?}"),
            })
            .collect(),
    )
}

pub async fn a_saved_device_is_found_by_its_token_hash<R, O>(devices: &R, organizations: &O)
where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let saved = stored(devices, ana, "hash-laptop", now()).await;

    let found = find(devices, "hash-laptop").await.expect("found by hash");
    assert_eq!(found, saved);
    assert_eq!(found.created_at(), now());
    assert_eq!(found.last_used_at(), now());
    assert_eq!(found.attempts(), None);
    assert!(find(devices, "nobody-has-this-hash").await.is_none());
    assert_eq!(devices.list_of(ana).await.unwrap(), vec![saved]);
}

pub async fn devices_are_listed_by_account<R, O>(devices: &R, organizations: &O)
where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let laptop = stored(devices, ana, "hash-laptop", now()).await;
    let phone = stored(devices, ana, "hash-phone", now()).await;
    let other = stored(devices, luis, "hash-other", now()).await;

    assert_eq!(
        ids_of(devices, ana).await,
        sorted(vec![laptop.id(), phone.id()])
    );
    assert_eq!(ids_of(devices, luis).await, vec![other.id()]);
}

pub async fn two_devices_never_share_a_token_hash<R, O>(
    devices: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let first = stored(devices, ana, "hash-shared", now()).await;
    let events_before = stored_event_ids().await;

    let (second, event) = add(ana, "hash-shared", now());
    assert!(devices.save_new(&second, &[event], &Ids).await.is_err());
    assert_eq!(ids_of(devices, ana).await, vec![first.id()]);
    assert_eq!(stored_event_ids().await, events_before);
}

pub async fn the_events_are_stored_with_the_device<R, O>(
    devices: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let (device, event) = add(ana, "hash-laptop", now());
    devices
        .save_new(&device, std::slice::from_ref(&event), &Ids)
        .await
        .unwrap();
    assert_eq!(stored_event_ids().await, vec![event.id()]);

    // An event already stored stores nothing, not even the device.
    let (again, _) = add(ana, "hash-phone", now());
    assert!(devices.save_new(&again, &[event], &Ids).await.is_err());
    assert!(find(devices, "hash-phone").await.is_none());
}

pub async fn attempts_are_counted_on_each_device_apart<R, O>(devices: &R, organizations: &O)
where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let laptop = stored(devices, ana, "hash-laptop", now()).await;
    let phone = stored(devices, ana, "hash-phone", now()).await;

    for _ in 0..5 {
        let decision = devices
            .register_attempt(laptop.id(), now(), policy())
            .await
            .unwrap();
        assert_eq!(decision, Some(AttemptDecision::Allowed));
    }
    let locked = Some(AttemptDecision::Locked {
        until: after(MINUTE),
    });
    let decision = devices.register_attempt(laptop.id(), now(), policy()).await;
    assert_eq!(decision, Ok(locked));

    let counted = find(devices, "hash-laptop").await.unwrap();
    let attempts = counted.attempts().expect("attempts were stored");
    assert_eq!(attempts.failures(), 5);
    assert_eq!(attempts.last_attempt_at(), now());
    assert_eq!(attempts.locked_until(), Some(after(MINUTE)));

    // The other device of the account keeps its own count.
    let decision = devices.register_attempt(phone.id(), now(), policy()).await;
    assert_eq!(decision, Ok(Some(AttemptDecision::Allowed)));
    let phone = find(devices, "hash-phone").await.unwrap();
    assert_eq!(phone.attempts().unwrap().failures(), 1);
}

pub async fn an_attempt_on_a_device_that_is_not_stored_counts_nothing<R, O>(
    devices: &R,
    _organizations: &O,
) where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let missing = KnownDeviceId::new(Id::new_v7(now()));
    let decision = devices.register_attempt(missing, now(), policy()).await;
    assert_eq!(decision, Ok(None));
    devices.mark_used(missing, now()).await.unwrap();
    assert!(find(devices, "hash-missing").await.is_none());
}

/// The heart of the port: attempts at the same time on one device are
/// counted one by one, so they cannot all slip under the limit.
pub async fn attempts_at_the_same_time_are_counted_one_by_one<R, O>(devices: &R, organizations: &O)
where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let laptop = stored(devices, ana, "hash-laptop", now()).await;

    let all = (0..20).map(|_| devices.register_attempt(laptop.id(), now(), policy()));
    let decisions = futures::future::join_all(all).await;

    let allowed = decisions
        .iter()
        .filter(|decision| **decision == Ok(Some(AttemptDecision::Allowed)))
        .count();
    let locked = decisions
        .iter()
        .filter(|decision| {
            **decision
                == Ok(Some(AttemptDecision::Locked {
                    until: after(MINUTE),
                }))
        })
        .count();
    assert_eq!((allowed, locked), (5, 15), "{decisions:?}");
    let counted = find(devices, "hash-laptop").await.unwrap();
    assert_eq!(counted.attempts().unwrap().failures(), 5);
}

pub async fn marking_a_device_used_starts_its_count_again<R, O>(devices: &R, organizations: &O)
where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let laptop = stored(devices, ana, "hash-laptop", now()).await;
    for _ in 0..5 {
        devices
            .register_attempt(laptop.id(), now(), policy())
            .await
            .unwrap();
    }

    devices.mark_used(laptop.id(), after(DAY)).await.unwrap();
    let used = find(devices, "hash-laptop").await.unwrap();
    assert_eq!(used.attempts(), None);
    assert_eq!(used.last_used_at(), after(DAY));
    assert_eq!(used.created_at(), now());

    // The last use never goes back.
    devices.mark_used(laptop.id(), now()).await.unwrap();
    let used = find(devices, "hash-laptop").await.unwrap();
    assert_eq!(used.last_used_at(), after(DAY));
}

/// Beyond the maximum, the least recently used devices are forgotten, in
/// the same operation that stores the new one, each with its event.
pub async fn the_least_recently_used_devices_are_forgotten_beyond_the_maximum<R, O>(
    devices: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let mut kept = Vec::new();
    for day in 0..KnownDevice::MAX_PER_ACCOUNT {
        let at = after(DAY * u32::try_from(day).unwrap());
        kept.push(stored(devices, ana, &format!("hash-{day}"), at).await);
    }
    let of_luis = stored(devices, luis, "hash-luis", now()).await;
    // The first one was used lately: the second is now the least recent.
    devices
        .mark_used(kept[0].id(), after(DAY * 30))
        .await
        .unwrap();
    let least_recent = kept.remove(1);

    let (newest, event) = add(ana, "hash-newest", after(DAY * 31));
    let forgotten = devices
        .save_new(&newest, std::slice::from_ref(&event), &Ids)
        .await
        .unwrap();

    assert_eq!(forgotten_ids(&forgotten), vec![least_recent.id()]);
    let IdentityEvent::KnownDeviceForgotten {
        account_id,
        occurred_at,
        ..
    } = &forgotten[0]
    else {
        unreachable!()
    };
    assert_eq!((*account_id, *occurred_at), (ana, after(DAY * 31)));
    kept.push(newest);
    assert_eq!(
        ids_of(devices, ana).await,
        sorted(kept.iter().map(KnownDevice::id).collect())
    );
    assert_eq!(ids_of(devices, luis).await, vec![of_luis.id()]);
    let events = stored_event_ids().await;
    assert!(events.contains(&event.id()));
    assert!(events.contains(&forgotten[0].id()));
}

/// Two new devices of one account stored at the same time never leave it
/// more than the maximum.
pub async fn new_devices_at_the_same_time_never_exceed_the_maximum<R, O>(
    devices: &R,
    organizations: &O,
) where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    for day in 0..KnownDevice::MAX_PER_ACCOUNT {
        let at = after(DAY * u32::try_from(day).unwrap());
        stored(devices, ana, &format!("hash-{day}"), at).await;
    }

    let later = after(DAY * 40);
    let (first, first_event) = add(ana, "hash-first", later);
    let (second, second_event) = add(ana, "hash-second", later);
    let (first_forgotten, second_forgotten) = futures::join!(
        devices.save_new(&first, std::slice::from_ref(&first_event), &Ids),
        devices.save_new(&second, std::slice::from_ref(&second_event), &Ids),
    );
    let mut forgotten = first_forgotten.unwrap();
    forgotten.extend(second_forgotten.unwrap());

    let listed = ids_of(devices, ana).await;
    assert_eq!(listed.len(), KnownDevice::MAX_PER_ACCOUNT, "{listed:?}");
    assert!(listed.contains(&first.id()) && listed.contains(&second.id()));
    assert_eq!(forgotten.len(), 2, "{forgotten:?}");
    assert!(find(devices, "hash-0").await.is_none());
    assert!(find(devices, "hash-1").await.is_none());
}

pub async fn forgetting_the_devices_of_an_account_keeps_the_exception<R, O>(
    devices: &R,
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let laptop = stored(devices, ana, "hash-laptop", now()).await;
    let phone = stored(devices, ana, "hash-phone", now()).await;
    let tablet = stored(devices, ana, "hash-tablet", now()).await;
    let of_luis = stored(devices, luis, "hash-luis", now()).await;

    let forgotten = devices
        .forget_all_of(ana, Some(laptop.id()), after(DAY), &Ids)
        .await
        .unwrap();
    assert_eq!(
        forgotten_ids(&forgotten),
        sorted(vec![phone.id(), tablet.id()])
    );
    assert!(
        forgotten
            .iter()
            .all(|e| e.account_id() == ana && e.occurred_at() == after(DAY))
    );
    assert_eq!(ids_of(devices, ana).await, vec![laptop.id()]);
    assert_eq!(ids_of(devices, luis).await, vec![of_luis.id()]);
    let events = stored_event_ids().await;
    assert!(forgotten.iter().all(|e| events.contains(&e.id())));

    // Forgetting again finds nothing more to forget.
    let again = devices
        .forget_all_of(ana, Some(laptop.id()), after(DAY), &Ids)
        .await
        .unwrap();
    assert!(again.is_empty(), "{again:?}");
}

pub async fn forgetting_every_device_of_an_account<R, O>(devices: &R, organizations: &O)
where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    let luis = account(organizations, "luis").await;
    let laptop = stored(devices, ana, "hash-laptop", now()).await;
    let phone = stored(devices, ana, "hash-phone", now()).await;
    let of_luis = stored(devices, luis, "hash-luis", now()).await;

    let forgotten = devices.forget_all_of(ana, None, now(), &Ids).await.unwrap();
    assert_eq!(
        forgotten_ids(&forgotten),
        sorted(vec![laptop.id(), phone.id()])
    );
    assert!(ids_of(devices, ana).await.is_empty());
    assert_eq!(ids_of(devices, luis).await, vec![of_luis.id()]);
}

pub async fn forgetting_unused_devices_deletes_only_those<R, O>(devices: &R, organizations: &O)
where
    R: KnownDeviceRepository,
    O: OrganizationRepository,
{
    let ana = account(organizations, "ana").await;
    stored(devices, ana, "hash-old", now()).await;
    let used = stored(devices, ana, "hash-used", now()).await;
    let recent = stored(devices, ana, "hash-recent", after(DAY * 10)).await;
    devices.mark_used(used.id(), after(DAY * 5)).await.unwrap();

    // Exactly a lifetime after its last use, the old one stops counting.
    devices
        .forget_unused(now().saturating_add(KnownDevice::UNUSED_LIFETIME))
        .await
        .unwrap();
    assert_eq!(
        ids_of(devices, ana).await,
        sorted(vec![used.id(), recent.id()])
    );
    assert!(find(devices, "hash-old").await.is_none());

    devices
        .forget_unused(after(DAY * 5).saturating_add(KnownDevice::UNUSED_LIFETIME))
        .await
        .unwrap();
    assert_eq!(ids_of(devices, ana).await, vec![recent.id()]);
}
