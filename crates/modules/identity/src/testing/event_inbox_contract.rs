//! Contract of [`EventInbox`] for the events of identity: what every adapter
//! must do, whatever its storage (D29).
//!
//! Each function is one case and expects an **empty** storage. The events
//! are stored through the organization repository, as the use cases do, and
//! the inbox under test must read the same storage: the cases take both.

use std::time::Duration;

use ceiba_kernel::{EventInbox, Id, PendingEvent, Subscription, Timestamp};

use crate::application::ports::{
    FoundingOutcome, OrganizationRepository, RegisterMemberOutcome, SaveMemberOutcome,
};
use crate::domain::{
    Account, AccountId, Email, IdentityEvent, Organization, OrganizationId, OrganizationMember,
    OrganizationName, PasswordHash, TeamCode, Username,
};

const READER: Subscription = Subscription {
    name: "contract.reader",
    kinds: &[
        "OrganizationFounded",
        "MemberJoinedOrganization",
        "MemberExpelled",
    ],
};

const OTHER_READER: Subscription = Subscription {
    name: "contract.other-reader",
    kinds: &[
        "OrganizationFounded",
        "MemberJoinedOrganization",
        "MemberExpelled",
    ],
};

const ONLY_EXPULSIONS: Subscription = Subscription {
    name: "contract.expulsions",
    kinds: &["MemberExpelled"],
};

/// An instant with milliseconds, to catch a storage that drops them.
fn at(seconds: u64) -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z")
        .unwrap()
        .saturating_add(Duration::from_secs(seconds))
}

fn new_id() -> Id {
    Id::new_v7(at(0))
}

fn team_code() -> TeamCode {
    TeamCode::parse("K7QM-2XRD-9TFA").unwrap()
}

fn registration(username: &str, now: Timestamp) -> (Account, IdentityEvent) {
    Account::register(
        AccountId::new(new_id()),
        new_id(),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        now,
    )
}

/// What the cases store: the events of interest, oldest first.
struct Team {
    organization: Organization,
    founder: AccountId,
    /// The founding, then each joining and expulsion, as stored.
    events: Vec<IdentityEvent>,
}

/// Founds an organization at `at(1)`; its events are `AccountRegistered`
/// and `OrganizationFounded`, but only the second is of interest.
async fn found<O: OrganizationRepository>(organizations: &O) -> Team {
    let (account, registered) = registration("ana", at(1));
    let (organization, owner, founded) = Organization::found(
        OrganizationId::new(new_id()),
        new_id(),
        OrganizationName::new("Ceiba").unwrap(),
        team_code(),
        account.id(),
        at(1),
    );
    let outcome = organizations
        .save_founding(
            &account,
            &organization,
            &owner,
            &[registered, founded.clone()],
        )
        .await
        .unwrap();
    assert_eq!(outcome, FoundingOutcome::Saved);
    Team {
        organization,
        founder: account.id(),
        events: vec![founded],
    }
}

/// A new account joins with the team code at `now`.
async fn join<O: OrganizationRepository>(
    organizations: &O,
    team: &mut Team,
    username: &str,
    now: Timestamp,
) -> OrganizationMember {
    let (account, registered) = registration(username, now);
    let (member, joined) = team
        .organization
        .admit_with_code(&team_code(), account.id(), new_id(), now)
        .unwrap();
    let outcome = organizations
        .register_member(
            &account,
            &member,
            &team_code(),
            &[registered, joined.clone()],
        )
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::Saved);
    team.events.push(joined);
    member
}

/// The founder expels `member` at `now`.
async fn expel<O: OrganizationRepository>(
    organizations: &O,
    team: &mut Team,
    member: &OrganizationMember,
    now: Timestamp,
) {
    let mut expelled = member.clone();
    let event = expelled.expel(new_id(), team.founder, now).unwrap();
    let outcome = organizations
        .save_member(&expelled, None, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    team.events.push(event);
}

/// Founding, two joinings and an expulsion, at increasing instants.
async fn seeded<O: OrganizationRepository>(organizations: &O) -> Team {
    let mut team = found(organizations).await;
    let luis = join(organizations, &mut team, "luis", at(2)).await;
    join(organizations, &mut team, "marta", at(3)).await;
    expel(organizations, &mut team, &luis, at(4)).await;
    team
}

/// When the cases that do not care about waits ask: after everything.
fn later() -> Timestamp {
    at(1000)
}

async fn pending_at<I: EventInbox<IdentityEvent>>(
    inbox: &I,
    subscription: Subscription,
    limit: usize,
    now: Timestamp,
) -> Vec<PendingEvent<IdentityEvent>> {
    let pending = inbox.pending(subscription, limit, now).await.unwrap();
    for pending in &pending {
        assert_eq!(pending.id, pending.event.id());
    }
    pending
}

async fn pending<I: EventInbox<IdentityEvent>>(
    inbox: &I,
    subscription: Subscription,
    limit: usize,
) -> Vec<IdentityEvent> {
    pending_at(inbox, subscription, limit, later())
        .await
        .into_iter()
        .map(|pending| pending.event)
        .collect()
}

/// The events pending at `now`, without their failure counts.
async fn events_at<I: EventInbox<IdentityEvent>>(
    inbox: &I,
    subscription: Subscription,
    limit: usize,
    now: Timestamp,
) -> Vec<IdentityEvent> {
    pending_at(inbox, subscription, limit, now)
        .await
        .into_iter()
        .map(|pending| pending.event)
        .collect()
}

pub async fn an_empty_storage_has_nothing_pending<I: EventInbox<IdentityEvent>>(inbox: &I) {
    assert!(pending(inbox, READER, 10).await.is_empty());
}

pub async fn only_the_requested_kinds_are_pending<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;

    let expulsions = pending(inbox, ONLY_EXPULSIONS, 10).await;
    let expected: Vec<_> = team
        .events
        .iter()
        .filter(|event| event.name() == "MemberExpelled")
        .cloned()
        .collect();
    assert_eq!(expulsions, expected);
    assert_eq!(expulsions.len(), 1);

    // The registrations are stored too, but nobody asked for them.
    let all = pending(inbox, READER, 10).await;
    assert!(all.iter().all(|e| e.name() != "AccountRegistered"));
}

pub async fn events_stored_before_any_delivery_are_pending<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    assert_eq!(pending(inbox, READER, 10).await, team.events);
}

pub async fn the_oldest_events_come_first<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    let events = pending(inbox, READER, 10).await;
    let instants: Vec<_> = events.iter().map(IdentityEvent::occurred_at).collect();
    let mut sorted = instants.clone();
    sorted.sort();
    assert_eq!(instants, sorted);
    assert_eq!(events, team.events);
}

pub async fn the_limit_is_respected<O: OrganizationRepository, I: EventInbox<IdentityEvent>>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    assert_eq!(pending(inbox, READER, 2).await, team.events[..2]);
    assert_eq!(pending(inbox, READER, 1).await, team.events[..1]);
    assert_eq!(pending(inbox, READER, 100).await, team.events);
    assert!(pending(inbox, READER, 0).await.is_empty());
}

pub async fn an_acknowledged_event_is_no_longer_pending_for_that_subscriber<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    inbox
        .acknowledge(READER.name, team.events[0].id(), at(1000))
        .await
        .unwrap();
    inbox
        .acknowledge(READER.name, team.events[2].id(), at(1000))
        .await
        .unwrap();

    let expected = vec![team.events[1].clone(), team.events[3].clone()];
    assert_eq!(pending(inbox, READER, 10).await, expected);
    // The limit counts what is still pending.
    assert_eq!(pending(inbox, READER, 1).await, expected[..1]);
}

pub async fn an_acknowledged_event_is_still_pending_for_another_subscriber<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    for event in &team.events {
        inbox
            .acknowledge(READER.name, event.id(), at(1000))
            .await
            .unwrap();
    }
    assert!(pending(inbox, READER, 10).await.is_empty());
    assert_eq!(pending(inbox, OTHER_READER, 10).await, team.events);
}

pub async fn acknowledging_twice_is_fine<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    let id = team.events[0].id();
    inbox.acknowledge(READER.name, id, at(1000)).await.unwrap();
    inbox.acknowledge(READER.name, id, at(1000)).await.unwrap();
    assert_eq!(pending(inbox, READER, 10).await, team.events[1..]);
}

/// Two processes may deliver the same event at the same time: both
/// acknowledgements succeed and the event is acknowledged once.
pub async fn acknowledging_at_the_same_time_is_fine<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    let id = team.events[0].id();
    let (first, second) = futures::future::join(
        inbox.acknowledge(READER.name, id, at(1000)),
        inbox.acknowledge(READER.name, id, at(1000)),
    )
    .await;
    first.unwrap();
    second.unwrap();
    assert_eq!(pending(inbox, READER, 10).await, team.events[1..]);
}

/// Every field survives the storage: the variant, the identifiers, the
/// instant with its milliseconds.
pub async fn the_decoded_event_equals_the_stored_one<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    let events = pending(inbox, READER, 10).await;
    assert_eq!(events.len(), team.events.len());
    for (read, stored) in events.iter().zip(&team.events) {
        assert_eq!(read, stored);
        assert_eq!(read.name(), stored.name());
        assert_eq!(read.id(), stored.id());
        assert_eq!(read.occurred_at(), stored.occurred_at());
    }
    assert!(matches!(
        events.first(),
        Some(IdentityEvent::OrganizationFounded { .. })
    ));
    assert!(matches!(
        events.last(),
        Some(IdentityEvent::MemberExpelled { expelled_by, .. }) if *expelled_by == team.founder
    ));
}

/// An event whose handler failed is not pending until its wait is over, and
/// is again exactly at the instant the wait ends.
pub async fn a_failure_hides_the_event_until_its_retry_time<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    let waiting = team.events[1].id();
    inbox
        .record_failure(READER.name, waiting, 1, at(100))
        .await
        .unwrap();

    let others: Vec<_> = [0, 2, 3].iter().map(|&n| team.events[n].clone()).collect();
    let just_before = at(100).as_unix_millis() - 1;
    let just_before = Timestamp::from_unix_millis(just_before).unwrap();
    assert_eq!(events_at(inbox, READER, 10, at(0)).await, others);
    assert_eq!(events_at(inbox, READER, 10, just_before).await, others);
    // Once due it is ready since its retry, so it comes after the others.
    let mut all = others.clone();
    all.push(team.events[1].clone());
    assert_eq!(events_at(inbox, READER, 10, at(100)).await, all);
    assert_eq!(events_at(inbox, READER, 10, at(101)).await, all);
}

/// The reason for the waits: events that keep failing must not take the
/// places of the ones behind them.
pub async fn a_waiting_event_does_not_take_a_place_in_the_limit<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    for event in &team.events[..2] {
        inbox
            .record_failure(READER.name, event.id(), 1, at(100))
            .await
            .unwrap();
    }
    assert_eq!(events_at(inbox, READER, 2, at(50)).await, team.events[2..]);
    assert_eq!(events_at(inbox, READER, 1, at(50)).await, team.events[2..3]);
}

/// Each pending event says how many times its handler has failed on it.
pub async fn pending_events_report_their_failures<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    inbox
        .record_failure(READER.name, team.events[1].id(), 3, at(10))
        .await
        .unwrap();
    inbox
        .record_failure(READER.name, team.events[3].id(), 1, at(11))
        .await
        .unwrap();

    // Ready since: events 0 and 2 occurred at 1 and 3, then the retries.
    let attempts: Vec<u32> = pending_at(inbox, READER, 10, at(11))
        .await
        .iter()
        .map(|pending| pending.attempts)
        .collect();
    assert_eq!(attempts, vec![0, 0, 3, 1]);
    // Nothing recorded for the other subscriber.
    let attempts: Vec<u32> = pending_at(inbox, OTHER_READER, 10, at(11))
        .await
        .iter()
        .map(|pending| pending.attempts)
        .collect();
    assert_eq!(attempts, vec![0, 0, 0, 0]);
}

/// A new failure replaces the previous one: attempts and instant.
pub async fn recording_a_failure_again_replaces_it<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    let id = team.events[0].id();
    inbox
        .record_failure(READER.name, id, 1, at(100))
        .await
        .unwrap();
    inbox
        .record_failure(READER.name, id, 2, at(50))
        .await
        .unwrap();

    // Still waiting at 49, not at 50: the second record is the one that counts.
    assert_eq!(events_at(inbox, READER, 10, at(49)).await, team.events[1..]);
    let due = pending_at(inbox, READER, 10, at(50)).await;
    assert_eq!(due.len(), 4);
    // Ready since its retry (50), it comes last.
    assert_eq!(due[3].attempts, 2);

    // And a later one can push it forward again.
    inbox
        .record_failure(READER.name, id, 3, at(200))
        .await
        .unwrap();
    assert_eq!(
        events_at(inbox, READER, 10, at(150)).await,
        team.events[1..]
    );
    assert_eq!(pending_at(inbox, READER, 10, at(200)).await[3].attempts, 3);
}

/// Delivering an event ends its wait for good, and acknowledging twice is
/// still fine afterwards.
pub async fn acknowledging_clears_the_failure<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    let id = team.events[0].id();
    inbox
        .record_failure(READER.name, id, 2, at(100))
        .await
        .unwrap();
    inbox.acknowledge(READER.name, id, at(60)).await.unwrap();
    inbox.acknowledge(READER.name, id, at(61)).await.unwrap();

    assert_eq!(events_at(inbox, READER, 10, at(0)).await, team.events[1..]);
    assert_eq!(
        events_at(inbox, READER, 10, at(500)).await,
        team.events[1..]
    );
    // The failure of another subscriber on the same event is not touched.
    inbox
        .record_failure(OTHER_READER.name, id, 1, at(100))
        .await
        .unwrap();
    inbox.acknowledge(READER.name, id, at(62)).await.unwrap();
    assert_eq!(
        events_at(inbox, OTHER_READER, 10, at(50)).await,
        team.events[1..]
    );
    // Ready since its retry (100), the event comes after the others.
    let mut after_retry = team.events[1..].to_vec();
    after_retry.push(team.events[0].clone());
    assert_eq!(
        events_at(inbox, OTHER_READER, 10, at(100)).await,
        after_retry
    );
}

/// What one subscriber's handler fails on does not make another wait.
pub async fn failures_are_per_subscriber<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let team = seeded(organizations).await;
    for event in &team.events {
        inbox
            .record_failure(READER.name, event.id(), 5, at(100))
            .await
            .unwrap();
    }
    assert!(events_at(inbox, READER, 10, at(50)).await.is_empty());
    let other = pending_at(inbox, OTHER_READER, 10, at(50)).await;
    assert_eq!(other.len(), team.events.len());
    assert!(other.iter().all(|pending| pending.attempts == 0));
}

/// Order is by the instant the event occurred, then by identifier, whatever
/// the order they were stored in.
pub async fn events_come_in_order_of_instant_then_identifier<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let mut team = found(organizations).await;
    // Stored in this order: the latest instant first, then two at the same
    // instant, then an earlier one.
    join(organizations, &mut team, "luis", at(9)).await;
    join(organizations, &mut team, "marta", at(5)).await;
    join(organizations, &mut team, "sara", at(5)).await;
    join(organizations, &mut team, "pablo", at(3)).await;

    let mut expected = team.events.clone();
    expected.sort_by_key(|event| (event.occurred_at(), event.id()));
    // The instants really are out of order as stored, and really repeat.
    assert_ne!(expected, team.events);
    let instants: Vec<_> = expected.iter().map(IdentityEvent::occurred_at).collect();
    assert!(instants.windows(2).any(|pair| pair[0] == pair[1]));

    assert_eq!(pending(inbox, READER, 10).await, expected);
    assert_eq!(pending(inbox, READER, 3).await, expected[..3]);
}

/// Order is by the instant since which an event is ready: when it occurred
/// if it never failed, when its wait ends (`retry_at`) if it did; then by
/// identifier. A failed event goes behind newer events that never failed
/// whose instant is earlier than its retry, and ahead of those later.
pub async fn events_come_in_order_of_the_instant_they_are_ready_since<
    O: OrganizationRepository,
    I: EventInbox<IdentityEvent>,
>(
    organizations: &O,
    inbox: &I,
) {
    let mut team = found(organizations).await;
    join(organizations, &mut team, "luis", at(10)).await;
    join(organizations, &mut team, "marta", at(20)).await;
    join(organizations, &mut team, "sara", at(30)).await;
    let [founded, luis, marta, sara] = [0, 1, 2, 3].map(|index| team.events[index].clone());

    // Ready since: founded 1, sara 15, marta 20, luis 25. Luis occurred
    // first but its retry is later than marta's occurrence; sara's retry
    // is earlier than her own occurrence (as if recorded from a clock that
    // lags), so she comes before marta.
    inbox
        .record_failure(READER.name, luis.id(), 1, at(25))
        .await
        .unwrap();
    inbox
        .record_failure(READER.name, sara.id(), 1, at(15))
        .await
        .unwrap();

    let expected = vec![founded, sara, marta, luis];
    assert_eq!(events_at(inbox, READER, 10, later()).await, expected);
    assert_eq!(events_at(inbox, READER, 2, later()).await, expected[..2]);
}
