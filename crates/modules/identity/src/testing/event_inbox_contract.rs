//! Contract of [`EventInbox`] for the events of identity: what every adapter
//! must do, whatever its storage (D29).
//!
//! Each function is one case and expects an **empty** storage. The events
//! are stored through the organization repository, as the use cases do, and
//! the inbox under test must read the same storage: the cases take both.

use std::time::Duration;

use ceiba_kernel::{EventInbox, Id, Subscription, Timestamp};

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

async fn pending<I: EventInbox<IdentityEvent>>(
    inbox: &I,
    subscription: Subscription,
    limit: usize,
) -> Vec<IdentityEvent> {
    inbox
        .pending(subscription, limit)
        .await
        .unwrap()
        .into_iter()
        .map(|pending| {
            assert_eq!(pending.id, pending.event.id());
            pending.event
        })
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
        .acknowledge(READER.name, team.events[0].id())
        .await
        .unwrap();
    inbox
        .acknowledge(READER.name, team.events[2].id())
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
        inbox.acknowledge(READER.name, event.id()).await.unwrap();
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
    inbox.acknowledge(READER.name, id).await.unwrap();
    inbox.acknowledge(READER.name, id).await.unwrap();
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
        inbox.acknowledge(READER.name, id),
        inbox.acknowledge(READER.name, id),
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
