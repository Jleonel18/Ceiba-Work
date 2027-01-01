//! Contract of [`OrganizationRepository`]: what every adapter must do,
//! whatever its storage.
//!
//! Each function is one case and expects an **empty** storage. Founding and
//! registering a member store accounts too, so the cases take both
//! repositories of the same storage: the organizations under test and the
//! accounts, to check what was stored with them. The cases with two
//! operations "at the same time" start both before awaiting either, so an
//! adapter that checks and saves in two steps fails.
//!
//! The port has no way to read events back, so the cases about events take
//! `stored_event_ids`: a function of the test that reads, straight from the
//! storage, the identifiers of every event stored so far.

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{
    AccountRepository, FoundAnotherOutcome, FoundingOutcome, JoinOutcome, OrganizationRepository,
    RegisterMemberOutcome, SaveMemberOutcome, SaveOrganizationOutcome, SaveOutcome,
    TransferOutcome,
};
use crate::domain::{
    Absence, Account, AccountId, Email, IdentityEvent, Organization, OrganizationId,
    OrganizationMember, OrganizationName, OrganizationRole, OwnershipTransfer, OwnershipTransferId,
    PasswordHash, PasswordResetId, TeamCode, Username,
};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z").unwrap()
}

/// After [`now`], also with milliseconds.
fn later() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-12T09:30:00.456Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

fn team_code() -> TeamCode {
    TeamCode::parse("K7QM-2XRD-9TFA").unwrap()
}

fn another_team_code() -> TeamCode {
    TeamCode::parse("AAAA-BBBB-CCCC").unwrap()
}

fn sorted(mut ids: Vec<Id>) -> Vec<Id> {
    ids.sort();
    ids
}

/// A brand-new account, not saved yet, and the event of its registration.
fn registration(username: &str) -> (Account, IdentityEvent) {
    Account::register(
        AccountId::new(new_id()),
        new_id(),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        now(),
    )
}

/// Everything founding an organization stores, not saved yet.
struct Founding {
    account: Account,
    organization: Organization,
    owner: OrganizationMember,
    events: Vec<IdentityEvent>,
}

fn founding(username: &str, name: &str, team_code: TeamCode) -> Founding {
    let (account, registered) = registration(username);
    let (organization, owner, founded) = Organization::found(
        OrganizationId::new(new_id()),
        new_id(),
        OrganizationName::new(name).unwrap(),
        team_code,
        account.id(),
        now(),
    );
    Founding {
        account,
        organization,
        owner,
        events: vec![registered, founded],
    }
}

async fn found<O: OrganizationRepository>(organizations: &O, founding: &Founding) {
    let outcome = organizations
        .save_founding(
            &founding.account,
            &founding.organization,
            &founding.owner,
            &founding.events,
        )
        .await
        .unwrap();
    assert_eq!(outcome, FoundingOutcome::Saved);
}

/// Everything joining an organization with its code stores, not saved yet.
struct Joining {
    account: Account,
    member: OrganizationMember,
    events: Vec<IdentityEvent>,
}

fn joining(organization: &Organization, username: &str) -> Joining {
    let (account, registered) = registration(username);
    let (member, joined) = organization
        .admit_with_code(&team_code(), account.id(), new_id(), later())
        .unwrap();
    Joining {
        account,
        member,
        events: vec![registered, joined],
    }
}

async fn join<O: OrganizationRepository>(organizations: &O, joining: &Joining) {
    let outcome = organizations
        .register_member(
            &joining.account,
            &joining.member,
            &team_code(),
            &joining.events,
        )
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::Saved);
}

/// The next revision of a stored member, with another role, also for what
/// the domain refuses (an Owner's role, or the same one).
fn changed(member: &OrganizationMember, role: OrganizationRole) -> OrganizationMember {
    OrganizationMember::restore(
        member.organization_id(),
        member.account_id(),
        role,
        member.absence(),
        member.revision() + 1,
        member.admission_revision(),
        member.created_at(),
        later(),
    )
}

/// An event of a change of a member, for the cases that only need an
/// identifier to check that it is stored or not.
fn some_event(member: &OrganizationMember) -> IdentityEvent {
    IdentityEvent::MemberJoinedOrganization {
        event_id: new_id(),
        organization_id: member.organization_id(),
        account_id: member.account_id(),
        occurred_at: later(),
    }
}

fn ids(events: &[IdentityEvent]) -> Vec<Id> {
    events.iter().map(IdentityEvent::id).collect()
}

pub async fn an_empty_repository_has_no_organization<O: OrganizationRepository>(organizations: &O) {
    assert!(!organizations.has_any().await.unwrap());
    let id = OrganizationId::new(new_id());
    assert!(organizations.find_by_id(id).await.unwrap().is_none());
    let found = organizations.find_by_team_code(&team_code()).await.unwrap();
    assert!(found.is_none());
    assert!(organizations.list_members(id).await.unwrap().is_empty());
    let account_id = AccountId::new(new_id());
    assert!(
        organizations
            .memberships_of(account_id)
            .await
            .unwrap()
            .is_empty()
    );
}

pub async fn founding_stores_the_account_the_organization_and_its_owner<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba Work", team_code());
    found(organizations, &ana).await;
    assert!(organizations.has_any().await.unwrap());

    let account = accounts
        .find_by_id(ana.account.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(account.username(), ana.account.username());
    assert_eq!(account.email(), ana.account.email());

    let id = ana.organization.id();
    for found in [
        organizations.find_by_id(id).await.unwrap(),
        // The code as a person types it.
        organizations
            .find_by_team_code(&TeamCode::parse("k7qm 2xrd 9tfa").unwrap())
            .await
            .unwrap(),
    ] {
        let found = found.expect("the organization is found");
        assert_eq!(found.id(), id);
        assert_eq!(found.name().as_str(), "Ceiba Work");
        assert_eq!(found.team_code().to_string(), "K7QM-2XRD-9TFA");
        assert_eq!(found.created_at(), now());
        assert_eq!(found.updated_at(), now());
    }
    let other = organizations
        .find_by_team_code(&another_team_code())
        .await
        .unwrap();
    assert!(other.is_none());

    let owner = organizations
        .find_member(id, ana.account.id())
        .await
        .unwrap();
    assert_eq!(owner.as_ref(), Some(&ana.owner));
    let owner = owner.unwrap();
    assert_eq!(owner.role(), OrganizationRole::Owner);
    assert_eq!(owner.revision(), OrganizationMember::FIRST_REVISION);
    assert_eq!(owner.created_at(), now());

    assert_eq!(
        organizations.list_members(id).await.unwrap(),
        std::slice::from_ref(&ana.owner)
    );
    assert_eq!(
        organizations
            .memberships_of(ana.account.id())
            .await
            .unwrap(),
        std::slice::from_ref(&ana.owner)
    );
    assert_eq!(sorted(stored_event_ids().await), sorted(ids(&ana.events)));
}

/// The local account of local mode (D63), founded with its organization,
/// is stored without email or password, read back as local, and saved again
/// as any other account.
pub async fn founding_with_the_local_account_stores_it_without_email_or_password<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
) {
    let (account, registered) = Account::local(
        AccountId::new(new_id()),
        new_id(),
        Username::new("ana").unwrap(),
        now(),
    );
    let (organization, owner, founded) = Organization::found(
        OrganizationId::new(new_id()),
        new_id(),
        OrganizationName::new("Mi trabajo").unwrap(),
        team_code(),
        account.id(),
        now(),
    );
    let ana = Founding {
        account,
        organization,
        owner,
        events: vec![registered, founded],
    };
    assert!(accounts.find_local().await.unwrap().is_none());
    found(organizations, &ana).await;

    for found in [
        accounts.find_by_id(ana.account.id()).await.unwrap(),
        accounts
            .find_by_username(ana.account.username())
            .await
            .unwrap(),
    ] {
        let found = found.expect("the local account is found");
        assert!(found.is_local());
        assert_eq!(found.email(), None);
        assert_eq!(found.password_hash(), None);
        assert_eq!(found.username().as_str(), "ana");
    }
    assert_eq!(
        organizations
            .find_member(ana.organization.id(), ana.account.id())
            .await
            .unwrap()
            .map(|member| member.role()),
        Some(OrganizationRole::Owner)
    );
    let local = accounts
        .find_local()
        .await
        .unwrap()
        .expect("the local account is found as such");
    assert_eq!(local.id(), ana.account.id());

    // Saving it again, as deactivating it would, finds it: no password is
    // the same as no password.
    let stored = accounts
        .find_by_id(ana.account.id())
        .await
        .unwrap()
        .unwrap();
    let deactivated = Account::restore(
        stored.id(),
        stored.username().clone(),
        None,
        None,
        stored.credential_version(),
        false,
        stored.created_at(),
        later(),
    );
    assert_eq!(
        accounts.save(&deactivated, &[]).await.unwrap(),
        SaveOutcome::Saved
    );
    let found = accounts
        .find_by_id(ana.account.id())
        .await
        .unwrap()
        .unwrap();
    assert!(!found.is_active());
    assert!(found.is_local());
}

pub async fn founding_refuses_when_an_organization_exists<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;

    let luis = founding("luis", "Otra", another_team_code());
    let outcome = organizations
        .save_founding(&luis.account, &luis.organization, &luis.owner, &luis.events)
        .await
        .unwrap();
    assert_eq!(outcome, FoundingOutcome::NotFirst);

    // Nothing of it was stored.
    let account = accounts.find_by_id(luis.account.id()).await.unwrap();
    assert!(account.is_none());
    let organization = organizations
        .find_by_id(luis.organization.id())
        .await
        .unwrap();
    assert!(organization.is_none());
    let by_code = organizations
        .find_by_team_code(&another_team_code())
        .await
        .unwrap();
    assert!(by_code.is_none());
    assert!(
        organizations
            .memberships_of(luis.account.id())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(sorted(stored_event_ids().await), sorted(ids(&ana.events)));
}

pub async fn simultaneous_foundings_save_exactly_one<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    let luis = founding("luis", "Otra", another_team_code());

    let (first, second) = futures::join!(
        organizations.save_founding(&ana.account, &ana.organization, &ana.owner, &ana.events),
        organizations.save_founding(&luis.account, &luis.organization, &luis.owner, &luis.events),
    );
    let (winner, loser) = match [first.unwrap(), second.unwrap()] {
        [FoundingOutcome::Saved, FoundingOutcome::NotFirst] => (&ana, &luis),
        [FoundingOutcome::NotFirst, FoundingOutcome::Saved] => (&luis, &ana),
        other => panic!("expected one saved and one not first, got {other:?}"),
    };

    let stored = organizations
        .find_by_team_code(winner.organization.team_code())
        .await
        .unwrap();
    assert_eq!(stored.map(|o| o.id()), Some(winner.organization.id()));
    let stored = organizations
        .find_by_team_code(loser.organization.team_code())
        .await
        .unwrap();
    assert!(stored.is_none());
    assert!(
        accounts
            .find_by_id(loser.account.id())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted(ids(&winner.events))
    );
}

/// Two founders "at the same time" with one username: the server is empty,
/// so the unique username cannot be what stops the second one.
pub async fn simultaneous_foundings_with_one_username_save_exactly_one<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
) {
    let one = founding("ana", "Ceiba", team_code());
    let other = founding("ana", "Otra", another_team_code());

    let (first, second) = futures::join!(
        organizations.save_founding(&one.account, &one.organization, &one.owner, &one.events),
        organizations.save_founding(
            &other.account,
            &other.organization,
            &other.owner,
            &other.events
        ),
    );
    let mut outcomes = [first.unwrap(), second.unwrap()];
    outcomes.sort_by_key(|outcome| *outcome != FoundingOutcome::Saved);
    assert_eq!(
        outcomes,
        [FoundingOutcome::Saved, FoundingOutcome::NotFirst]
    );

    let found = accounts
        .find_by_username(one.account.username())
        .await
        .unwrap();
    assert!(found.is_some());
}

/// `store_account_alone` stores an account of no organization behind the
/// ports' back: no port makes one, and with one organization per server an
/// account with a membership means founding is refused for that first.
pub async fn founding_refuses_a_taken_username_or_email<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    store_account_alone: impl AsyncFn(&Account),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    // An account of no organization: nothing makes one yet (it will, when a
    // member leaves their last one), but an account is global and its
    // username and email are unique in the server.
    let (ana, _) = registration("ana");
    store_account_alone(&ana).await;

    let twin = founding("ana", "Ceiba", team_code());
    let outcome = organizations
        .save_founding(&twin.account, &twin.organization, &twin.owner, &twin.events)
        .await
        .unwrap();
    assert_eq!(outcome, FoundingOutcome::UsernameTaken);

    // Same email as ana, another username.
    let (luis, registered) = Account::register(
        AccountId::new(new_id()),
        new_id(),
        Username::new("luis").unwrap(),
        Email::new("ana@ejemplo.com").unwrap(),
        PasswordHash::new("hash-of-luis"),
        now(),
    );
    let (organization, owner, founded) = Organization::found(
        OrganizationId::new(new_id()),
        new_id(),
        OrganizationName::new("Ceiba").unwrap(),
        team_code(),
        luis.id(),
        now(),
    );
    let outcome = organizations
        .save_founding(&luis, &organization, &owner, &[registered, founded])
        .await
        .unwrap();
    assert_eq!(outcome, FoundingOutcome::EmailTaken);

    assert!(
        organizations
            .find_by_team_code(&team_code())
            .await
            .unwrap()
            .is_none()
    );
    assert!(accounts.find_by_id(luis.id()).await.unwrap().is_none());
    assert_eq!(stored_event_ids().await, []);
}

pub async fn registering_a_member_stores_the_account_and_its_membership<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;

    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;

    let account = accounts
        .find_by_id(luis.account.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(account.username(), luis.account.username());

    let id = ana.organization.id();
    let member = organizations
        .find_member(id, luis.account.id())
        .await
        .unwrap()
        .expect("the member is found");
    assert_eq!(member, luis.member);
    assert_eq!(member.role(), OrganizationRole::Member);
    assert_eq!(member.revision(), OrganizationMember::FIRST_REVISION);
    assert_eq!(member.created_at(), later());

    let mut members: Vec<_> = organizations
        .list_members(id)
        .await
        .unwrap()
        .into_iter()
        .map(|m| (m.account_id().as_id(), m.role()))
        .collect();
    members.sort_by_key(|(account_id, _)| *account_id);
    let mut expected = vec![
        (ana.account.id().as_id(), OrganizationRole::Owner),
        (luis.account.id().as_id(), OrganizationRole::Member),
    ];
    expected.sort_by_key(|(account_id, _)| *account_id);
    assert_eq!(members, expected);

    let all_events = [ids(&ana.events), ids(&luis.events)].concat();
    assert_eq!(sorted(stored_event_ids().await), sorted(all_events));
}

pub async fn register_member_refuses_a_taken_username_or_email<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;

    let impostor = joining(&ana.organization, "ana");
    let outcome = organizations
        .register_member(
            &impostor.account,
            &impostor.member,
            &team_code(),
            &impostor.events,
        )
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::UsernameTaken);

    let (luis, registered) = Account::register(
        AccountId::new(new_id()),
        new_id(),
        Username::new("luis").unwrap(),
        Email::new("ana@ejemplo.com").unwrap(),
        PasswordHash::new("hash-of-luis"),
        now(),
    );
    let (member, joined) = ana
        .organization
        .admit_with_code(&team_code(), luis.id(), new_id(), later())
        .unwrap();
    let outcome = organizations
        .register_member(&luis, &member, &team_code(), &[registered, joined])
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::EmailTaken);

    assert!(accounts.find_by_id(luis.id()).await.unwrap().is_none());
    let members = organizations
        .list_members(ana.organization.id())
        .await
        .unwrap();
    assert_eq!(members, std::slice::from_ref(&ana.owner));
    assert_eq!(sorted(stored_event_ids().await), sorted(ids(&ana.events)));
}

/// A membership that is not the new account's, or a founding whose Owner
/// belongs to another organization, is a mistake of the caller: it is an
/// error and nothing is stored.
pub async fn a_membership_of_another_account_is_refused<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    let bea = founding("bea", "Otra", another_team_code());
    let result = organizations
        .save_founding(&ana.account, &ana.organization, &bea.owner, &ana.events)
        .await;
    assert!(result.is_err(), "{result:?}");
    assert!(
        organizations
            .find_by_id(ana.organization.id())
            .await
            .unwrap()
            .is_none()
    );

    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    let marta = joining(&ana.organization, "marta");
    let result = organizations
        .register_member(&luis.account, &marta.member, &team_code(), &luis.events)
        .await;
    assert!(result.is_err(), "{result:?}");

    assert!(
        accounts
            .find_by_id(luis.account.id())
            .await
            .unwrap()
            .is_none()
    );
    let members = organizations
        .list_members(ana.organization.id())
        .await
        .unwrap();
    assert_eq!(members, std::slice::from_ref(&ana.owner));
    assert_eq!(sorted(stored_event_ids().await), sorted(ids(&ana.events)));
}

pub async fn simultaneous_registrations_of_one_username_save_exactly_one<
    O: OrganizationRepository,
>(
    organizations: &O,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;

    let one = joining(&ana.organization, "luis");
    let other = joining(&ana.organization, "luis");
    let code = team_code();
    let (first, second) = futures::join!(
        organizations.register_member(&one.account, &one.member, &code, &one.events),
        organizations.register_member(&other.account, &other.member, &code, &other.events),
    );
    let mut outcomes = [first.unwrap(), second.unwrap()];
    outcomes.sort_by_key(|outcome| *outcome != RegisterMemberOutcome::Saved);
    assert_eq!(
        outcomes,
        [
            RegisterMemberOutcome::Saved,
            RegisterMemberOutcome::UsernameTaken
        ]
    );
    let members = organizations
        .list_members(ana.organization.id())
        .await
        .unwrap();
    assert_eq!(members.len(), 2);
}

pub async fn memberships_are_found_by_account_and_by_organization<O: OrganizationRepository>(
    organizations: &O,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;

    assert_eq!(
        organizations
            .memberships_of(luis.account.id())
            .await
            .unwrap(),
        std::slice::from_ref(&luis.member)
    );
    let stranger = AccountId::new(new_id());
    assert!(
        organizations
            .memberships_of(stranger)
            .await
            .unwrap()
            .is_empty()
    );
    let found = organizations
        .find_member(ana.organization.id(), stranger)
        .await
        .unwrap();
    assert!(found.is_none());
    let elsewhere = organizations
        .find_member(OrganizationId::new(new_id()), luis.account.id())
        .await
        .unwrap();
    assert!(elsewhere.is_none());
}

pub async fn a_member_one_revision_ahead_is_saved_with_its_events<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let before = stored_event_ids().await;

    let admin = changed(&luis.member, OrganizationRole::Admin);
    let event = some_event(&admin);
    let outcome = organizations
        .save_member(&admin, None, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);

    let stored = organizations
        .find_member(ana.organization.id(), luis.account.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored, admin);
    assert_eq!(stored.revision(), 2);
    assert_eq!(stored.created_at(), later());
    assert_eq!(stored.updated_at(), later());
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );

    // The copy that is up to date can change again.
    let back = changed(&stored, OrganizationRole::Member);
    let outcome = organizations.save_member(&back, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
}

pub async fn a_stale_copy_of_a_member_is_refused<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let before = stored_event_ids().await;

    // Two changes made on the same copy: the second one read it stale.
    let first = changed(&luis.member, OrganizationRole::Admin);
    let second = changed(&luis.member, OrganizationRole::Member);
    let outcome = organizations.save_member(&first, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    let event = some_event(&second);
    let outcome = organizations
        .save_member(&second, None, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    // Nor the copy from before any change, nor one that skips a revision.
    let outcome = organizations
        .save_member(&luis.member, None, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);
    let skipping = changed(
        &changed(&first, OrganizationRole::Member),
        OrganizationRole::Admin,
    );
    let outcome = organizations
        .save_member(&skipping, None, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    // Nor a member that is not stored.
    let stranger = OrganizationMember::restore(
        ana.organization.id(),
        AccountId::new(new_id()),
        OrganizationRole::Member,
        None,
        2,
        1,
        now(),
        later(),
    );
    let outcome = organizations
        .save_member(&stranger, None, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    let stored = organizations
        .find_member(ana.organization.id(), luis.account.id())
        .await
        .unwrap();
    assert_eq!(stored, Some(first));
    assert_eq!(stored_event_ids().await, before);
}

pub async fn simultaneous_saves_of_one_member_save_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let before = stored_event_ids().await;

    let admin = changed(&luis.member, OrganizationRole::Admin);
    let member = OrganizationMember::restore(
        luis.member.organization_id(),
        luis.member.account_id(),
        OrganizationRole::Member,
        None,
        2,
        luis.member.admission_revision(),
        luis.member.created_at(),
        later(),
    );
    let (admin_event, member_event) = (some_event(&admin), some_event(&member));
    let (first, second) = futures::join!(
        organizations.save_member(&admin, None, std::slice::from_ref(&admin_event)),
        organizations.save_member(&member, None, std::slice::from_ref(&member_event)),
    );
    let (winner, event) = match [first.unwrap(), second.unwrap()] {
        [SaveMemberOutcome::Saved, SaveMemberOutcome::Stale] => (admin, admin_event),
        [SaveMemberOutcome::Stale, SaveMemberOutcome::Saved] => (member, member_event),
        other => panic!("expected one saved and one stale, got {other:?}"),
    };
    let stored = organizations
        .find_member(ana.organization.id(), luis.account.id())
        .await
        .unwrap();
    assert_eq!(stored, Some(winner));
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );
}

pub async fn an_organization_never_has_two_owners<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let before = stored_event_ids().await;

    let second_owner = changed(&luis.member, OrganizationRole::Owner);
    let event = some_event(&second_owner);
    let saved = organizations
        .save_member(&second_owner, None, std::slice::from_ref(&event))
        .await;
    assert!(saved.is_err());

    let stored = organizations
        .find_member(ana.organization.id(), luis.account.id())
        .await
        .unwrap();
    assert_eq!(stored, Some(luis.member.clone()));
    assert_eq!(stored_event_ids().await, before);

    // The Owner may be saved again as the Owner.
    let owner = changed(&ana.owner, OrganizationRole::Owner);
    let outcome = organizations.save_member(&owner, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
}

/// Expelling and readmitting are changes of the member like any other: the
/// expulsion is stored and read back in every way a member is found.
pub async fn an_expelled_member_is_stored_as_expelled<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let before = stored_event_ids().await;

    let mut expelled = luis.member.clone();
    let expelled_event = expelled.expel(new_id(), ana.account.id(), later()).unwrap();
    let outcome = organizations
        .save_member(&expelled, None, std::slice::from_ref(&expelled_event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);

    let found = organizations
        .find_member(ana.organization.id(), luis.account.id())
        .await
        .unwrap();
    assert_eq!(found.as_ref(), Some(&expelled));
    assert_eq!(
        found.unwrap().absence(),
        Some(Absence::Expelled { since: later() })
    );
    let listed = organizations
        .list_members(ana.organization.id())
        .await
        .unwrap();
    assert!(listed.contains(&expelled));
    let memberships = organizations
        .memberships_of(luis.account.id())
        .await
        .unwrap();
    assert_eq!(memberships, std::slice::from_ref(&expelled));

    let mut readmitted = expelled.clone();
    let readmitted_event = readmitted
        .readmit(new_id(), ana.account.id(), later())
        .unwrap();
    let outcome = organizations
        .save_member(&readmitted, None, std::slice::from_ref(&readmitted_event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    let found = organizations
        .find_member(ana.organization.id(), luis.account.id())
        .await
        .unwrap();
    assert_eq!(found, Some(readmitted));

    let mut expected = before;
    expected.extend([expelled_event.id(), readmitted_event.id()]);
    assert_eq!(sorted(stored_event_ids().await), sorted(expected));
}

/// The Owner keeps its role: saving it with another role would leave the
/// organization without an Owner. A transfer of ownership, when a story
/// adds it, must keep exactly one Owner throughout.
pub async fn an_organization_never_loses_its_owner<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let before = stored_event_ids().await;

    for role in [OrganizationRole::Admin, OrganizationRole::Member] {
        let demoted = changed(&ana.owner, role);
        let event = some_event(&demoted);
        let saved = organizations
            .save_member(&demoted, None, std::slice::from_ref(&event))
            .await;
        assert!(saved.is_err());

        let stored = organizations
            .find_member(ana.organization.id(), ana.account.id())
            .await
            .unwrap();
        assert_eq!(stored, Some(ana.owner.clone()));
        assert_eq!(stored_event_ids().await, before);
    }
}

/// The heart of the transaction: an event that cannot be stored (here, one
/// whose identifier is repeated) takes everything else down with it.
pub async fn an_event_that_cannot_be_stored_leaves_nothing<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    let twice = [ana.events[0].clone(), ana.events[0].clone()];
    let saved = organizations
        .save_founding(&ana.account, &ana.organization, &ana.owner, &twice)
        .await;
    assert!(saved.is_err());
    assert!(
        accounts
            .find_by_id(ana.account.id())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        organizations
            .find_by_id(ana.organization.id())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        organizations
            .memberships_of(ana.account.id())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(stored_event_ids().await, []);

    found(organizations, &ana).await;

    // An event that is already stored, attached to a new member.
    let luis = joining(&ana.organization, "luis");
    let saved = organizations
        .register_member(&luis.account, &luis.member, &team_code(), &ana.events[..1])
        .await;
    assert!(saved.is_err());
    assert!(
        accounts
            .find_by_id(luis.account.id())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        organizations
            .memberships_of(luis.account.id())
            .await
            .unwrap()
            .is_empty()
    );

    // And to a change of a member.
    let owner = changed(&ana.owner, OrganizationRole::Owner);
    let saved = organizations
        .save_member(&owner, None, &ana.events[..1])
        .await;
    assert!(saved.is_err());
    let stored = organizations
        .find_member(ana.organization.id(), ana.account.id())
        .await
        .unwrap();
    assert_eq!(stored, Some(ana.owner.clone()));

    assert_eq!(sorted(stored_event_ids().await), sorted(ids(&ana.events)));
}

/// A copy of the organization with the team code regenerated, and the event
/// of that change, as E1-8 makes them.
fn regenerated(organization: &Organization, team_code: TeamCode) -> (Organization, IdentityEvent) {
    let mut organization = organization.clone();
    let event =
        organization.regenerate_team_code(team_code, new_id(), AccountId::new(new_id()), later());
    (organization, event)
}

/// What a storage keeps of an organization, to compare two of them.
fn stored_fields(organization: &Organization) -> (OrganizationId, String, String, u32, Timestamp) {
    (
        organization.id(),
        organization.name().as_str().to_owned(),
        organization.team_code().to_string(),
        organization.revision(),
        organization.updated_at(),
    )
}

pub async fn an_organization_one_revision_ahead_is_saved_with_its_events<
    O: OrganizationRepository,
>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let before = stored_event_ids().await;

    let (changed, event) = regenerated(&ana.organization, another_team_code());
    let outcome = organizations
        .save_organization(&changed, &ana.owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Saved);

    let stored = organizations
        .find_by_id(ana.organization.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_fields(&stored), stored_fields(&changed));
    assert_eq!(stored.revision(), 2);
    assert_eq!(stored.created_at(), now());
    assert_eq!(stored.updated_at(), later());
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );

    // Only the new code finds it; the members are untouched.
    let by_new = organizations
        .find_by_team_code(&another_team_code())
        .await
        .unwrap()
        .map(|o| o.id());
    assert_eq!(by_new, Some(ana.organization.id()));
    let by_old = organizations.find_by_team_code(&team_code()).await.unwrap();
    assert!(by_old.is_none());
    let mut members: Vec<_> = organizations
        .list_members(ana.organization.id())
        .await
        .unwrap()
        .into_iter()
        .map(|m| m.account_id().as_id())
        .collect();
    members.sort();
    assert_eq!(
        members,
        sorted(vec![ana.account.id().as_id(), luis.account.id().as_id()])
    );

    // The copy that is up to date can change again.
    let (again, _) = regenerated(&stored, team_code());
    let outcome = organizations
        .save_organization(&again, &ana.owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Saved);
}

pub async fn a_stale_copy_of_an_organization_is_refused<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let before = stored_event_ids().await;

    // Two changes made on the same copy: the second one read it stale.
    let (first, _) = regenerated(&ana.organization, another_team_code());
    let (second, event) = regenerated(
        &ana.organization,
        TeamCode::parse("P3HW-8NCE-4JUB").unwrap(),
    );
    let outcome = organizations
        .save_organization(&first, &ana.owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Saved);
    let outcome = organizations
        .save_organization(&second, &ana.owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    // Nor the copy from before any change, nor one that skips a revision.
    let outcome = organizations
        .save_organization(&ana.organization, &ana.owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);
    let (skipping, _) = regenerated(&regenerated(&first, team_code()).0, team_code());
    let outcome = organizations
        .save_organization(&skipping, &ana.owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    // Nor an organization that is not stored.
    let pedro = founding("pedro", "Otra", TeamCode::parse("Q5RT-6YZG-7VKM").unwrap());
    let (stranger, _) = regenerated(&pedro.organization, team_code());
    let outcome = organizations
        .save_organization(&stranger, &pedro.owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    let stored = organizations
        .find_by_id(ana.organization.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_fields(&stored), stored_fields(&first));
    assert_eq!(stored_event_ids().await, before);
}

pub async fn simultaneous_saves_of_one_organization_save_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let before = stored_event_ids().await;

    let (one, one_event) = regenerated(&ana.organization, another_team_code());
    let (other, other_event) = regenerated(
        &ana.organization,
        TeamCode::parse("P3HW-8NCE-4JUB").unwrap(),
    );
    let (first, second) = futures::join!(
        organizations.save_organization(&one, &ana.owner, std::slice::from_ref(&one_event)),
        organizations.save_organization(&other, &ana.owner, std::slice::from_ref(&other_event)),
    );
    let (winner, event) = match [first.unwrap(), second.unwrap()] {
        [
            SaveOrganizationOutcome::Saved,
            SaveOrganizationOutcome::Stale,
        ] => (one, one_event),
        [
            SaveOrganizationOutcome::Stale,
            SaveOrganizationOutcome::Saved,
        ] => (other, other_event),
        other => panic!("expected one saved and one stale, got {other:?}"),
    };
    let stored = organizations
        .find_by_id(ana.organization.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_fields(&stored), stored_fields(&winner));
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );
}

/// A renaming and a new team code made on the same copy (E18-8, E1-8): the
/// second would put back what the first replaced, so it is refused, and on
/// the copy as it is now both stay.
pub async fn a_renaming_never_undoes_another_change<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let before = stored_event_ids().await;
    let renamed = |organization: &Organization| {
        let mut renamed = organization.clone();
        let name = OrganizationName::new("Ñandú & Cía. «Norte»").unwrap();
        let event = renamed
            .rename(name, "Ceiba", &ana.owner, new_id, later())
            .unwrap()
            .unwrap();
        (renamed, event)
    };

    let (stale, stale_event) = renamed(&ana.organization);
    let (regenerated, _) = regenerated(&ana.organization, another_team_code());
    let outcome = organizations
        .save_organization(&regenerated, &ana.owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Saved);
    let outcome = organizations
        .save_organization(&stale, &ana.owner, std::slice::from_ref(&stale_event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    let current = organizations.find_by_id(ana.organization.id()).await;
    let (again, event) = renamed(&current.unwrap().unwrap());
    let outcome = organizations
        .save_organization(&again, &ana.owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Saved);

    let stored = organizations.find_by_id(ana.organization.id()).await;
    let stored = stored.unwrap().unwrap();
    assert_eq!(stored_fields(&stored), stored_fields(&again));
    assert_eq!(stored.name().as_str(), "Ñandú & Cía. «Norte»");
    assert!(stored.team_code().matches(&another_team_code()));
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );
}

/// The membership the change was authorized with must still be the stored
/// one, at the same revision and not expelled: whoever loses the authority
/// while acting never gets the change saved.
pub async fn an_organization_change_by_an_actor_that_changed_is_refused<
    O: OrganizationRepository,
>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let admin = changed(&luis.member, OrganizationRole::Admin);
    let outcome = organizations.save_member(&admin, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);

    // Authorized as an Admin, expelled before the save.
    let mut expelled = admin.clone();
    expelled.expel(new_id(), ana.account.id(), later()).unwrap();
    let outcome = organizations
        .save_member(&expelled, None, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    let before = stored_event_ids().await;

    let (change, event) = regenerated(&ana.organization, another_team_code());
    let outcome = organizations
        .save_organization(&change, &admin, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    // Nor with the up-to-date copy, which is expelled.
    let outcome = organizations
        .save_organization(&change, &expelled, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    // Nor with a membership that is not stored.
    let stranger = joining(&ana.organization, "pedro");
    let outcome = organizations
        .save_organization(&change, &stranger.member, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    let stored = organizations
        .find_by_id(ana.organization.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_fields(&stored), stored_fields(&ana.organization));
    assert_eq!(stored_event_ids().await, before);

    // A membership of another organization is a mistake of the caller.
    let bea = founding("bea", "Otra", TeamCode::parse("Q5RT-6YZG-7VKM").unwrap());
    let result = organizations
        .save_organization(&change, &bea.owner, &[])
        .await;
    assert!(result.is_err(), "{result:?}");

    // The Owner, whose membership did not change, saves it.
    let outcome = organizations
        .save_organization(&change, &ana.owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Saved);
}

/// A registration admitted with a team code that was regenerated before it
/// is saved stores nothing, whatever else is wrong with it.
pub async fn a_registration_with_a_replaced_team_code_is_refused<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    // Admitted with the code it had, then the code changes.
    let luis = joining(&ana.organization, "luis");
    let impostor = joining(&ana.organization, "ana");
    let (change, _) = regenerated(&ana.organization, another_team_code());
    let outcome = organizations
        .save_organization(&change, &ana.owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Saved);
    let before = stored_event_ids().await;

    let outcome = organizations
        .register_member(&luis.account, &luis.member, &team_code(), &luis.events)
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::TeamCodeReplaced);
    // The code goes first: a taken username is not revealed.
    let outcome = organizations
        .register_member(
            &impostor.account,
            &impostor.member,
            &team_code(),
            &impostor.events,
        )
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::TeamCodeReplaced);

    assert!(
        accounts
            .find_by_id(luis.account.id())
            .await
            .unwrap()
            .is_none()
    );
    let members = organizations
        .list_members(ana.organization.id())
        .await
        .unwrap();
    assert_eq!(members, std::slice::from_ref(&ana.owner));
    assert_eq!(stored_event_ids().await, before);

    // With the code the organization has now, it is saved.
    let outcome = organizations
        .register_member(
            &luis.account,
            &luis.member,
            &another_team_code(),
            &luis.events,
        )
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::Saved);
}

/// The account of the actor must still be active when the change is saved:
/// whoever is deactivated while acting never gets it saved.
pub async fn an_organization_change_by_a_deactivated_actor_is_refused<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let deactivated = Account::restore(
        ana.account.id(),
        ana.account.username().clone(),
        ana.account.email().cloned(),
        ana.account.password_hash().cloned(),
        ana.account.credential_version(),
        false,
        ana.account.created_at(),
        later(),
    );
    let outcome = accounts.save(&deactivated, &[]).await.unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    let before = stored_event_ids().await;

    let (change, event) = regenerated(&ana.organization, another_team_code());
    let outcome = organizations
        .save_organization(&change, &ana.owner, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOrganizationOutcome::Stale);

    let stored = organizations
        .find_by_id(ana.organization.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_fields(&stored), stored_fields(&ana.organization));
    assert_eq!(stored_event_ids().await, before);
}

/// An Owner, an Admin (marta) and a Member (luis), stored: what the cases
/// about the actor of a change of a member start from.
struct Team {
    ana: Founding,
    marta: OrganizationMember,
    luis: OrganizationMember,
}

async fn team<O: OrganizationRepository>(organizations: &O) -> Team {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let marta = joining(&ana.organization, "marta");
    join(organizations, &marta).await;
    let luis = joining(&ana.organization, "luis");
    join(organizations, &luis).await;
    let admin = changed(&marta.member, OrganizationRole::Admin);
    let outcome = organizations.save_member(&admin, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    Team {
        ana,
        marta: admin,
        luis: luis.member,
    }
}

/// The membership the change of a member was authorized with must still be
/// the stored one, at the same revision and not expelled: whoever loses the
/// authority while acting never gets the change saved.
pub async fn a_member_change_by_an_actor_that_changed_is_refused<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let team = team(organizations).await;
    let mut expelled_luis = team.luis.clone();
    let event = expelled_luis
        .expel(new_id(), team.marta.account_id(), later())
        .unwrap();
    let events = std::slice::from_ref(&event);

    // Authorized as an Admin, expelled before the save.
    let mut expelled_marta = team.marta.clone();
    expelled_marta
        .expel(new_id(), team.ana.account.id(), later())
        .unwrap();
    let outcome = organizations
        .save_member(&expelled_marta, None, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    let before = stored_event_ids().await;

    let outcome = organizations
        .save_member(&expelled_luis, Some(&team.marta), events)
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    // Nor with the up-to-date copy, which is expelled.
    let outcome = organizations
        .save_member(&expelled_luis, Some(&expelled_marta), events)
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    // Nor with a copy at another revision: the Owner's, read before a
    // change of its own.
    let owner_now = changed(&team.ana.owner, OrganizationRole::Owner);
    let outcome = organizations
        .save_member(&owner_now, None, &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    let outcome = organizations
        .save_member(&expelled_luis, Some(&team.ana.owner), events)
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    // Nor with a membership that is not stored.
    let stranger = joining(&team.ana.organization, "pedro");
    let outcome = organizations
        .save_member(&expelled_luis, Some(&stranger.member), events)
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    let stored = organizations
        .find_member(team.ana.organization.id(), team.luis.account_id())
        .await
        .unwrap();
    assert_eq!(stored, Some(team.luis.clone()));
    assert_eq!(stored_event_ids().await, before);

    // A membership of another organization is a mistake of the caller.
    let bea = founding("bea", "Otra", TeamCode::parse("Q5RT-6YZG-7VKM").unwrap());
    let result = organizations
        .save_member(&expelled_luis, Some(&bea.owner), events)
        .await;
    assert!(result.is_err(), "{result:?}");
    assert_eq!(stored_event_ids().await, before);

    // The Owner, with the copy that is up to date, saves it.
    let outcome = organizations
        .save_member(&expelled_luis, Some(&owner_now), events)
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    let stored = organizations
        .find_member(team.ana.organization.id(), team.luis.account_id())
        .await
        .unwrap();
    assert_eq!(stored, Some(expelled_luis));
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );
}

/// The account of the actor must still be active when the change of a
/// member is saved.
pub async fn a_member_change_by_a_deactivated_actor_is_refused<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let team = team(organizations).await;
    let marta = accounts
        .find_by_id(team.marta.account_id())
        .await
        .unwrap()
        .unwrap();
    let deactivated = Account::restore(
        marta.id(),
        marta.username().clone(),
        marta.email().cloned(),
        marta.password_hash().cloned(),
        marta.credential_version(),
        false,
        marta.created_at(),
        later(),
    );
    let outcome = accounts.save(&deactivated, &[]).await.unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    let before = stored_event_ids().await;

    let mut expelled_luis = team.luis.clone();
    let event = expelled_luis
        .expel(new_id(), team.marta.account_id(), later())
        .unwrap();
    let outcome = organizations
        .save_member(
            &expelled_luis,
            Some(&team.marta),
            std::slice::from_ref(&event),
        )
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    let stored = organizations
        .find_member(team.ana.organization.id(), team.luis.account_id())
        .await
        .unwrap();
    assert_eq!(stored, Some(team.luis));
    assert_eq!(stored_event_ids().await, before);
}

/// An actor that changes its own membership is checked against the stored
/// one as it is before the change: the copy it read passes, an older one
/// does not. An Admin who steps down does it (E18-4).
pub async fn an_actor_changing_its_own_membership_is_checked_before_the_change<
    O: OrganizationRepository,
>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let team = team(organizations).await;
    let before = stored_event_ids().await;

    let own = changed(&team.marta, OrganizationRole::Member);
    let event = some_event(&own);
    let outcome = organizations
        .save_member(&own, Some(&team.marta), std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);

    // Its copy from before that change no longer authorizes the next one.
    let again = changed(&own, OrganizationRole::Admin);
    let other_event = some_event(&again);
    let outcome = organizations
        .save_member(
            &again,
            Some(&team.marta),
            std::slice::from_ref(&other_event),
        )
        .await
        .unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Stale);

    let stored = organizations
        .find_member(team.ana.organization.id(), team.marta.account_id())
        .await
        .unwrap();
    assert_eq!(stored, Some(own));
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );
}

/// How many times the cases "at the same time" repeat the race, each time
/// with new members, to shake out a storage that only fails sometimes
/// (for instance, two transactions that wait for each other).
const ROUNDS: usize = 20;

/// Two Admins expel each other at the same time: each save's actor is the
/// other's member. Exactly one is saved, the other is refused as stale
/// (never an error, never both, never waiting forever), and the
/// organization keeps one of them.
pub async fn admins_expelling_each_other_at_once_save_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    for round in 0..ROUNDS {
        let mut admins = Vec::new();
        for name in ["marta", "luis"] {
            let joined = joining(&ana.organization, &format!("{name}{round}"));
            join(organizations, &joined).await;
            let admin = changed(&joined.member, OrganizationRole::Admin);
            let outcome = organizations.save_member(&admin, None, &[]).await.unwrap();
            assert_eq!(outcome, SaveMemberOutcome::Saved);
            admins.push(admin);
        }
        let (marta, luis) = (admins[0].clone(), admins[1].clone());
        let before = stored_event_ids().await;

        let mut expelled_luis = luis.clone();
        let luis_event = expelled_luis
            .expel(new_id(), marta.account_id(), later())
            .unwrap();
        let mut expelled_marta = marta.clone();
        let marta_event = expelled_marta
            .expel(new_id(), luis.account_id(), later())
            .unwrap();
        let (first, second) = futures::join!(
            organizations.save_member(
                &expelled_luis,
                Some(&marta),
                std::slice::from_ref(&luis_event)
            ),
            organizations.save_member(
                &expelled_marta,
                Some(&luis),
                std::slice::from_ref(&marta_event)
            ),
        );
        let (first, second) = (first.unwrap(), second.unwrap());
        let (winner, kept, event) = match [first, second] {
            [SaveMemberOutcome::Saved, SaveMemberOutcome::Stale] => {
                (expelled_luis, marta, luis_event)
            }
            [SaveMemberOutcome::Stale, SaveMemberOutcome::Saved] => {
                (expelled_marta, luis, marta_event)
            }
            other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
        };
        let organization = ana.organization.id();
        let stored = organizations
            .find_member(organization, winner.account_id())
            .await
            .unwrap();
        assert_eq!(stored, Some(winner));
        let stored = organizations
            .find_member(organization, kept.account_id())
            .await
            .unwrap();
        assert_eq!(stored, Some(kept));
        assert_eq!(
            sorted(stored_event_ids().await),
            sorted([before, vec![event.id()]].concat())
        );
    }
}

/// Two changes of one member at the same time by the same actor: exactly
/// one is saved, as without an actor. Each save takes the same two rows,
/// so a storage that locks them in two steps would make them wait for each
/// other.
pub async fn simultaneous_saves_of_one_member_by_one_actor_save_exactly_one<
    O: OrganizationRepository,
>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    for round in 0..ROUNDS {
        let joined = joining(&ana.organization, &format!("luis{round}"));
        join(organizations, &joined).await;
        let before = stored_event_ids().await;

        let admin = changed(&joined.member, OrganizationRole::Admin);
        let mut expelled = joined.member.clone();
        let expelled_event = expelled.expel(new_id(), ana.account.id(), later()).unwrap();
        let admin_event = some_event(&admin);
        let (first, second) = futures::join!(
            organizations.save_member(&admin, Some(&ana.owner), std::slice::from_ref(&admin_event)),
            organizations.save_member(
                &expelled,
                Some(&ana.owner),
                std::slice::from_ref(&expelled_event)
            ),
        );
        let (winner, event) = match [first.unwrap(), second.unwrap()] {
            [SaveMemberOutcome::Saved, SaveMemberOutcome::Stale] => (admin, admin_event),
            [SaveMemberOutcome::Stale, SaveMemberOutcome::Saved] => (expelled, expelled_event),
            other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
        };
        let stored = organizations
            .find_member(ana.organization.id(), joined.account.id())
            .await
            .unwrap();
        assert_eq!(stored, Some(winner));
        assert_eq!(
            sorted(stored_event_ids().await),
            sorted([before, vec![event.id()]].concat())
        );
    }
}

/// A new member of the organization of `ana`, stored as an Admin.
async fn joined_admin<O: OrganizationRepository>(
    organizations: &O,
    ana: &Founding,
    username: &str,
) -> OrganizationMember {
    let joined = joining(&ana.organization, username);
    join(organizations, &joined).await;
    let admin = changed(&joined.member, OrganizationRole::Admin);
    let outcome = organizations.save_member(&admin, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
    admin
}

/// The member after `changed_by` removes it as an Admin, and its event.
fn removed_as_admin(
    member: &OrganizationMember,
    changed_by: AccountId,
) -> (OrganizationMember, IdentityEvent) {
    let mut removed = member.clone();
    let event = removed
        .change_role(new_id(), OrganizationRole::Member, changed_by, later())
        .unwrap();
    (removed, event)
}

/// The member after `expelled_by` expels it, and its event.
fn expelled_by(
    member: &OrganizationMember,
    expelled_by: AccountId,
) -> (OrganizationMember, IdentityEvent) {
    let mut expelled = member.clone();
    let event = expelled.expel(new_id(), expelled_by, later()).unwrap();
    (expelled, event)
}

/// Saves two changes at the same time and checks that exactly one is saved,
/// with its event and nothing of the other.
async fn save_exactly_one_of<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: &impl AsyncFn() -> Vec<Id>,
    [first, second]: [(&OrganizationMember, &OrganizationMember, IdentityEvent); 2],
    [first_before, second_before]: [&OrganizationMember; 2],
    round: usize,
) {
    let before = stored_event_ids().await;
    let (first_outcome, second_outcome) = futures::join!(
        organizations.save_member(first.0, Some(first.1), std::slice::from_ref(&first.2)),
        organizations.save_member(second.0, Some(second.1), std::slice::from_ref(&second.2)),
    );
    // The members as stored afterwards. When both changes are of one
    // member, the winner is the only one of it.
    let (expected, event) = match [first_outcome.unwrap(), second_outcome.unwrap()] {
        [SaveMemberOutcome::Saved, SaveMemberOutcome::Stale] => {
            let other = (first.0.account_id() != second.0.account_id()).then_some(second_before);
            ([Some(first.0), other], first.2.id())
        }
        [SaveMemberOutcome::Stale, SaveMemberOutcome::Saved] => {
            let other = (first.0.account_id() != second.0.account_id()).then_some(first_before);
            ([Some(second.0), other], second.2.id())
        }
        other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
    };
    for member in expected.into_iter().flatten() {
        let stored = organizations
            .find_member(member.organization_id(), member.account_id())
            .await
            .unwrap();
        assert_eq!(stored.as_ref(), Some(member));
    }
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event]].concat())
    );
}

/// Two Admins remove each other at the same time (E18-4): exactly one is
/// saved, and the organization keeps one of them as Admin.
pub async fn admins_removing_each_other_at_once_save_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    for round in 0..ROUNDS {
        let marta = joined_admin(organizations, &ana, &format!("marta{round}")).await;
        let luis = joined_admin(organizations, &ana, &format!("luis{round}")).await;
        let (removed_luis, luis_event) = removed_as_admin(&luis, marta.account_id());
        let (removed_marta, marta_event) = removed_as_admin(&marta, luis.account_id());
        save_exactly_one_of(
            organizations,
            &stored_event_ids,
            [
                (&removed_luis, &marta, luis_event),
                (&removed_marta, &luis, marta_event),
            ],
            [&luis, &marta],
            round,
        )
        .await;
    }
}

/// A member is appointed by one actor while another expels them: exactly
/// one is saved, so nobody ends both expelled and appointed.
pub async fn appointing_and_expelling_one_member_at_once_save_exactly_one<
    O: OrganizationRepository,
>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let marta = joined_admin(organizations, &ana, "marta").await;
    for round in 0..ROUNDS {
        let luis = joining(&ana.organization, &format!("luis{round}"));
        join(organizations, &luis).await;
        let luis = luis.member;
        let mut appointed = luis.clone();
        let appointed_event = appointed
            .change_role(new_id(), OrganizationRole::Admin, ana.account.id(), later())
            .unwrap();
        let (expelled, expelled_event) = expelled_by(&luis, marta.account_id());
        save_exactly_one_of(
            organizations,
            &stored_event_ids,
            [
                (&appointed, &ana.owner, appointed_event),
                (&expelled, &marta, expelled_event),
            ],
            [&luis, &luis],
            round,
        )
        .await;
    }
}

/// An Admin steps down while another expels them: exactly one is saved. One
/// save's actor is the member it changes, the other's member.
pub async fn stepping_down_while_being_expelled_saves_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined_admin(organizations, &ana, "luis").await;
    for round in 0..ROUNDS {
        let marta = joined_admin(organizations, &ana, &format!("marta{round}")).await;
        let (stepped_down, stepped_event) = removed_as_admin(&marta, marta.account_id());
        let (expelled, expelled_event) = expelled_by(&marta, luis.account_id());
        save_exactly_one_of(
            organizations,
            &stored_event_ids,
            [
                (&stepped_down, &marta, stepped_event),
                (&expelled, &luis, expelled_event),
            ],
            [&marta, &marta],
            round,
        )
        .await;
    }
}

// --- Transfer of ownership (E18-5) ---

/// `owner` offers the ownership to `recipient`: the transfer and its event,
/// not saved yet.
fn offering(
    owner: &OrganizationMember,
    recipient: &OrganizationMember,
) -> (OwnershipTransfer, IdentityEvent) {
    let id = OwnershipTransferId::new(new_id());
    OwnershipTransfer::offer(id, new_id(), owner, recipient, 1, now()).unwrap()
}

async fn save_offer<O: OrganizationRepository>(
    organizations: &O,
    owner: &OrganizationMember,
    recipient: &OrganizationMember,
) -> OwnershipTransfer {
    let (transfer, event) = offering(owner, recipient);
    let outcome = organizations
        .save_ownership_offer(&transfer, None, owner, recipient, &[event])
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Saved);
    transfer
}

/// Both members after the transfer is accepted, and its event.
fn accepted(
    transfer: &OwnershipTransfer,
    owner: &OrganizationMember,
    recipient: &OrganizationMember,
) -> (OrganizationMember, OrganizationMember, IdentityEvent) {
    let (mut owner, mut recipient) = (owner.clone(), recipient.clone());
    let event = transfer
        .accept(
            new_id(),
            &mut owner,
            &mut recipient,
            transfer.recipient_credentials(),
            later(),
        )
        .unwrap();
    (owner, recipient, event)
}

/// A new member of the organization of `ana`, stored.
async fn joined<O: OrganizationRepository>(
    organizations: &O,
    ana: &Founding,
    username: &str,
) -> Joining {
    let joined = joining(&ana.organization, username);
    join(organizations, &joined).await;
    joined
}

async fn stored_member<O: OrganizationRepository>(
    organizations: &O,
    member: &OrganizationMember,
) -> OrganizationMember {
    organizations
        .find_member(member.organization_id(), member.account_id())
        .await
        .unwrap()
        .unwrap()
}

/// Stores `account` as a deactivated one, without touching its memberships.
async fn deactivate<A: AccountRepository>(accounts: &A, account: &Account) {
    let deactivated = Account::restore(
        account.id(),
        account.username().clone(),
        account.email().cloned(),
        account.password_hash().cloned(),
        account.credential_version(),
        false,
        account.created_at(),
        later(),
    );
    let outcome = accounts.save(&deactivated, &[]).await.unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
}

/// The account after its password was set with a one-time code, not saved
/// yet, and the event.
fn password_reset(account: &Account) -> (Account, IdentityEvent) {
    let mut account = account.clone();
    let event = account.reset_password(
        new_id(),
        PasswordHash::new("hash-of-another-password"),
        PasswordResetId::new(new_id()),
        later(),
    );
    (account, event)
}

/// What a change of password changes of an account.
fn password_of(account: &Account) -> (Option<String>, u32) {
    let hash = account.password_hash().map(|hash| hash.as_str().to_owned());
    (hash, account.credential_version())
}

async fn stored_password<A: AccountRepository>(
    accounts: &A,
    id: AccountId,
) -> (Option<String>, u32) {
    password_of(&accounts.find_by_id(id).await.unwrap().unwrap())
}

/// An offer is read back whole, and changes no member.
pub async fn an_offer_of_ownership_is_stored_with_its_event<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let id = ana.organization.id();
    let before = stored_event_ids().await;
    assert_eq!(
        organizations.find_ownership_transfer(id).await.unwrap(),
        None
    );

    let (transfer, event) = offering(&ana.owner, &luis.member);
    let event_id = event.id();
    let outcome = organizations
        .save_ownership_offer(&transfer, None, &ana.owner, &luis.member, &[event])
        .await
        .unwrap();

    assert_eq!(outcome, TransferOutcome::Saved);
    assert_eq!(
        organizations.find_ownership_transfer(id).await.unwrap(),
        Some(transfer)
    );
    assert_eq!(
        stored_member(organizations, &ana.owner).await,
        ana.owner,
        "the owner does not change"
    );
    assert_eq!(
        stored_member(organizations, &luis.member).await,
        luis.member
    );
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event_id]].concat())
    );
}

/// An organization has one transfer: another is saved only in the place of
/// the one it names, and a refused one leaves the stored one.
pub async fn an_offer_of_ownership_only_replaces_the_one_it_names<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await.member;
    let marta = joined(organizations, &ana, "marta").await.member;
    let first = save_offer(organizations, &ana.owner, &luis).await;
    let before = stored_event_ids().await;
    let id = ana.organization.id();

    let (second, event) = offering(&ana.owner, &marta);
    for replaced in [None, Some(OwnershipTransferId::new(new_id()))] {
        let outcome = organizations
            .save_ownership_offer(
                &second,
                replaced,
                &ana.owner,
                &marta,
                std::slice::from_ref(&event),
            )
            .await
            .unwrap();
        assert_eq!(outcome, TransferOutcome::Stale, "{replaced:?}");
        assert_eq!(
            organizations
                .find_ownership_transfer(id)
                .await
                .unwrap()
                .as_ref(),
            Some(&first)
        );
    }
    assert_eq!(sorted(stored_event_ids().await), sorted(before));

    let outcome = organizations
        .save_ownership_offer(&second, Some(first.id()), &ana.owner, &marta, &[event])
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Saved);
    assert_eq!(
        organizations.find_ownership_transfer(id).await.unwrap(),
        Some(second)
    );
}

/// An offer is not saved when the Owner or the recipient changed after they
/// were read, and the one it would replace stays.
pub async fn an_offer_of_ownership_with_a_member_that_changed_is_refused<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let marta = joined(organizations, &ana, "marta").await.member;
    let first = save_offer(organizations, &ana.owner, &marta).await;

    // Expelled after it was read.
    let luis = joined(organizations, &ana, "luis").await.member;
    let (expelled, _) = expelled_by(&luis, ana.account.id());
    organizations
        .save_member(&expelled, Some(&ana.owner), &[])
        .await
        .unwrap();
    // With another role, and with the account deactivated.
    let pedro = joined(organizations, &ana, "pedro").await.member;
    let promoted = changed(&pedro, OrganizationRole::Admin);
    organizations
        .save_member(&promoted, None, &[])
        .await
        .unwrap();
    let eva = joined(organizations, &ana, "eva").await;
    deactivate(accounts, &eva.account).await;
    // An Owner that is not at the revision it was read at.
    let old_owner = changed(&ana.owner, OrganizationRole::Owner);

    let before = stored_event_ids().await;
    for (owner, recipient) in [
        (&ana.owner, &luis),
        (&ana.owner, &pedro),
        (&ana.owner, &eva.member),
        (&old_owner, &marta),
    ] {
        let (transfer, event) = offering(owner, recipient);
        let outcome = organizations
            .save_ownership_offer(&transfer, Some(first.id()), owner, recipient, &[event])
            .await
            .unwrap();
        assert_eq!(outcome, TransferOutcome::Stale);
    }
    assert_eq!(
        organizations
            .find_ownership_transfer(ana.organization.id())
            .await
            .unwrap(),
        Some(first)
    );
    assert_eq!(sorted(stored_event_ids().await), sorted(before));
}

/// A transfer ends once, and only by someone who has not changed.
pub async fn a_transfer_of_ownership_ends_once<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await.member;
    let transfer = save_offer(organizations, &ana.owner, &luis).await;
    let id = ana.organization.id();
    let before = stored_event_ids().await;

    let another_revision = changed(&luis, OrganizationRole::Member);
    let outcome = organizations
        .end_ownership_transfer(
            transfer.id(),
            &another_revision,
            &[transfer.reject(new_id(), later())],
        )
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Stale);
    assert!(
        organizations
            .find_ownership_transfer(id)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(sorted(stored_event_ids().await), sorted(before.clone()));

    let cancelled = transfer.cancel(new_id(), ana.account.id(), later());
    let outcome = organizations
        .end_ownership_transfer(transfer.id(), &ana.owner, std::slice::from_ref(&cancelled))
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Saved);
    assert_eq!(
        organizations.find_ownership_transfer(id).await.unwrap(),
        None
    );

    let outcome = organizations
        .end_ownership_transfer(transfer.id(), &luis, &[transfer.reject(new_id(), later())])
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Stale);
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![cancelled.id()]].concat())
    );
}

/// An accepted transfer changes both members at once and disappears. It
/// works for a Member and for an Admin, and only once.
pub async fn a_handover_of_ownership_changes_both_members<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await.member;
    let id = ana.organization.id();

    // To a Member, and back to who is now an Admin.
    let (mut owner, mut recipient) = (ana.owner.clone(), luis);
    for _ in 0..2 {
        let transfer = save_offer(organizations, &owner, &recipient).await;
        let before = stored_event_ids().await;
        let (previous, new, event) = accepted(&transfer, &owner, &recipient);
        let events = [event];
        for expected in [TransferOutcome::Saved, TransferOutcome::Stale] {
            let outcome = organizations
                .save_ownership_handover(transfer.id(), &previous, &new, &events)
                .await
                .unwrap();
            assert_eq!(outcome, expected);
        }
        assert_eq!(stored_member(organizations, &previous).await, previous);
        assert_eq!(stored_member(organizations, &new).await, new);
        assert_eq!(new.role(), OrganizationRole::Owner);
        assert_eq!(previous.role(), OrganizationRole::Admin);
        assert_eq!(
            organizations.find_ownership_transfer(id).await.unwrap(),
            None
        );
        assert_eq!(
            sorted(stored_event_ids().await),
            sorted([before, ids(&events)].concat())
        );
        (owner, recipient) = (new, previous);
    }
}

/// A handover is saved whole or not at all: nothing is stored when the
/// transfer is another one, when either member changed, or when the event
/// cannot be stored.
pub async fn a_handover_of_ownership_that_cannot_be_saved_changes_nothing<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let transfer = save_offer(organizations, &ana.owner, &luis.member).await;
    let before = stored_event_ids().await;
    let (previous, new, event) = accepted(&transfer, &ana.owner, &luis.member);

    let later_owner = changed(&previous, OrganizationRole::Admin);
    let later_recipient = changed(&new, OrganizationRole::Owner);
    let another = OwnershipTransferId::new(new_id());
    for (id, previous, new) in [
        (another, &previous, &new),
        (transfer.id(), &later_owner, &new),
        (transfer.id(), &previous, &later_recipient),
    ] {
        let outcome = organizations
            .save_ownership_handover(id, previous, new, std::slice::from_ref(&event))
            .await
            .unwrap();
        assert_eq!(outcome, TransferOutcome::Stale);
    }
    // The first event of the organization is stored already.
    let repeated = organizations
        .save_ownership_handover(transfer.id(), &previous, &new, &ana.events[..1])
        .await;
    assert!(repeated.is_err(), "{repeated:?}");
    // The account of who accepts is deactivated.
    deactivate(accounts, &luis.account).await;
    let outcome = organizations
        .save_ownership_handover(transfer.id(), &previous, &new, &[event])
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Stale);

    assert_eq!(stored_member(organizations, &ana.owner).await, ana.owner);
    assert_eq!(
        stored_member(organizations, &luis.member).await,
        luis.member
    );
    assert_eq!(
        organizations
            .find_ownership_transfer(ana.organization.id())
            .await
            .unwrap(),
        Some(transfer)
    );
    assert_eq!(sorted(stored_event_ids().await), sorted(before));
}

/// A password that changed after the offer ends it (E18-5): whoever set it
/// may not be whom the Owner chose.
pub async fn a_password_change_ends_an_offer_of_ownership<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let transfer = save_offer(organizations, &ana.owner, &luis.member).await;
    let (reset, _) = password_reset(&luis.account);
    let outcome = accounts
        .save_password_reset(&reset, std::slice::from_ref(&luis.member), &[])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    let before = stored_event_ids().await;

    let (previous, new, event) = accepted(&transfer, &ana.owner, &luis.member);
    let outcome = organizations
        .save_ownership_handover(transfer.id(), &previous, &new, &[event])
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Stale);
    // Nor an offer prepared before the change; the stored one stays.
    let (late, event) = offering(&ana.owner, &luis.member);
    let outcome = organizations
        .save_ownership_offer(
            &late,
            Some(transfer.id()),
            &ana.owner,
            &luis.member,
            &[event],
        )
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Stale);
    assert_eq!(
        organizations
            .find_ownership_transfer(ana.organization.id())
            .await
            .unwrap(),
        Some(transfer.clone())
    );
    assert_eq!(stored_member(organizations, &ana.owner).await, ana.owner);
    assert_eq!(sorted(stored_event_ids().await), sorted(before));

    // One offered with the new password takes its place and is accepted.
    let id = OwnershipTransferId::new(new_id());
    let version = reset.credential_version();
    let (again, _) =
        OwnershipTransfer::offer(id, new_id(), &ana.owner, &luis.member, version, now()).unwrap();
    let outcome = organizations
        .save_ownership_offer(&again, Some(transfer.id()), &ana.owner, &luis.member, &[])
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Saved);
    let (previous, new, _) = accepted(&again, &ana.owner, &luis.member);
    let outcome = organizations
        .save_ownership_handover(id, &previous, &new, &[])
        .await
        .unwrap();
    assert_eq!(outcome, TransferOutcome::Saved);
}

/// A one-time code never changes the password of an Owner (D22).
pub async fn the_password_of_an_owner_is_not_reset<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let marta = joined_admin(organizations, &ana, "marta").await;
    let before = stored_event_ids().await;

    let (reset, event) = password_reset(&ana.account);
    let outcome = accounts
        .save_password_reset(&reset, std::slice::from_ref(&ana.owner), &[event])
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Stale);
    assert_eq!(
        stored_password(accounts, ana.account.id()).await,
        password_of(&ana.account)
    );
    assert_eq!(sorted(stored_event_ids().await), sorted(before.clone()));

    let account = accounts.find_by_id(marta.account_id()).await.unwrap();
    let (reset, event) = password_reset(&account.unwrap());
    let outcome = accounts
        .save_password_reset(
            &reset,
            std::slice::from_ref(&marta),
            std::slice::from_ref(&event),
        )
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    assert_eq!(
        stored_password(accounts, marta.account_id()).await,
        password_of(&reset)
    );
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id()]].concat())
    );
}

/// Of accepting the ownership and setting the password of the same person
/// with a code at the same time, exactly one is saved: nobody becomes an
/// Owner with a password somebody else may have chosen.
pub async fn accepting_while_the_password_is_reset_saves_exactly_one<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let mut owner = ana.owner.clone();
    let mut replaced = None;
    for round in 0..ROUNDS {
        let luis = joined(organizations, &ana, &format!("luis{round}")).await;
        let (transfer, _) = offering(&owner, &luis.member);
        let outcome = organizations
            .save_ownership_offer(&transfer, replaced, &owner, &luis.member, &[])
            .await
            .unwrap();
        assert_eq!(outcome, TransferOutcome::Saved);
        let (previous, new, _) = accepted(&transfer, &owner, &luis.member);
        let (reset, _) = password_reset(&luis.account);
        let accept = organizations.save_ownership_handover(transfer.id(), &previous, &new, &[]);
        let set = accounts.save_password_reset(&reset, std::slice::from_ref(&luis.member), &[]);
        // Each one starts first in half of the rounds.
        let (accept, set) = if round % 2 == 0 {
            futures::join!(accept, set)
        } else {
            let (set, accept) = futures::join!(set, accept);
            (accept, set)
        };
        let stored = stored_password(accounts, luis.account.id()).await;
        match (accept.unwrap(), set.unwrap()) {
            (TransferOutcome::Saved, SaveOutcome::Stale) => {
                assert_eq!(stored_member(organizations, &new).await, new);
                assert_eq!(stored, password_of(&luis.account));
                (owner, replaced) = (new, None);
            }
            (TransferOutcome::Stale, SaveOutcome::Saved) => {
                assert_eq!(stored_member(organizations, &owner).await, owner);
                assert_eq!(stored, password_of(&reset));
                replaced = Some(transfer.id());
            }
            other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
        }
    }
}

/// What a deactivation changes of an account, and its password, which it
/// does not.
fn activation_of(account: &Account) -> (bool, u32, Option<String>, Timestamp) {
    let (password, credential_version) = password_of(account);
    (
        account.is_active(),
        credential_version,
        password,
        account.updated_at(),
    )
}

/// The account deactivated, with all its memberships.
async fn deactivated<O: OrganizationRepository>(
    organizations: &O,
    account: &Account,
) -> (Account, Vec<OrganizationMember>, IdentityEvent) {
    let mut memberships = organizations.memberships_of(account.id()).await.unwrap();
    let mut account = account.clone();
    let event = account
        .deactivate(new_id(), &mut memberships, later())
        .unwrap();
    (account, memberships, event)
}

/// Deactivating and reactivating an account is saved whole, with each of
/// its memberships and the event, or not at all. `join_another` makes the
/// account a member of another organization, stored behind the ports.
pub async fn an_activation_is_saved_with_every_membership_or_not_at_all<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
    join_another: impl AsyncFn(AccountId) -> OrganizationId,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let another = join_another(luis.account.id()).await;
    let elsewhere = organizations
        .find_member(another, luis.account.id())
        .await
        .unwrap()
        .unwrap();
    let before = stored_event_ids().await;

    // Without one of its memberships, or with an old one, nothing is saved.
    let (account, memberships, event) = deactivated(organizations, &luis.account).await;
    assert_eq!(memberships.len(), 2);
    let events = std::slice::from_ref(&event);
    let mut late = memberships.clone();
    late[1].account_activation_changed(later());
    for wrong in [&memberships[..1], &late[..], &[][..]] {
        let outcome = accounts.save_activation(&account, wrong, events).await;
        assert_eq!(outcome, Ok(SaveOutcome::Stale));
    }
    // Nor with a membership of somebody else.
    let foreign = [memberships[0].clone(), ana.owner.clone()];
    assert!(
        accounts
            .save_activation(&account, &foreign, events)
            .await
            .is_err()
    );
    // Nor if the account itself changed meanwhile.
    let mut stale = account.clone();
    stale.reactivate(new_id(), &mut [], later()).unwrap();
    let outcome = accounts.save_activation(&stale, &memberships, events).await;
    assert_eq!(outcome, Ok(SaveOutcome::Stale));
    let stored = accounts.find_by_id(luis.account.id()).await.unwrap();
    assert_eq!(
        activation_of(&stored.unwrap()),
        activation_of(&luis.account)
    );
    assert_eq!(
        stored_member(organizations, &luis.member).await,
        luis.member
    );
    assert_eq!(stored_member(organizations, &elsewhere).await, elsewhere);
    assert_eq!(sorted(stored_event_ids().await), sorted(before.clone()));

    // The whole of it is.
    let outcome = accounts
        .save_activation(&account, &memberships, events)
        .await;
    assert_eq!(outcome, Ok(SaveOutcome::Saved));
    let stored = accounts.find_by_id(account.id()).await.unwrap();
    assert_eq!(activation_of(&stored.unwrap()), activation_of(&account));
    for member in &memberships {
        assert_eq!(&stored_member(organizations, member).await, member);
    }
    // Once only.
    let outcome = accounts
        .save_activation(&account, &memberships, events)
        .await;
    assert_eq!(outcome, Ok(SaveOutcome::Stale));

    // And back, with whoever else untouched.
    let mut account = account;
    let mut memberships = memberships;
    let back = account
        .reactivate(new_id(), &mut memberships, later())
        .unwrap();
    let outcome = accounts
        .save_activation(&account, &memberships, std::slice::from_ref(&back))
        .await;
    assert_eq!(outcome, Ok(SaveOutcome::Saved));
    let stored = accounts.find_by_id(account.id()).await.unwrap();
    assert_eq!(activation_of(&stored.unwrap()), activation_of(&account));
    for member in &memberships {
        assert_eq!(&stored_member(organizations, member).await, member);
    }
    assert_eq!(stored_member(organizations, &ana.owner).await, ana.owner);
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted([before, vec![event.id(), back.id()]].concat())
    );
}

/// Of accepting the ownership and deactivating the account of the same
/// person at the same time, exactly one is saved: no organization is left
/// with an Owner whose account is deactivated.
pub async fn accepting_while_the_account_is_deactivated_saves_exactly_one<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let mut owner = ana.owner.clone();
    let mut replaced = None;
    for round in 0..ROUNDS {
        let luis = joined(organizations, &ana, &format!("luis{round}")).await;
        let (transfer, _) = offering(&owner, &luis.member);
        let outcome = organizations
            .save_ownership_offer(&transfer, replaced, &owner, &luis.member, &[])
            .await
            .unwrap();
        assert_eq!(outcome, TransferOutcome::Saved);
        let (previous, new, _) = accepted(&transfer, &owner, &luis.member);
        let (account, memberships, _) = deactivated(organizations, &luis.account).await;
        let accept = organizations.save_ownership_handover(transfer.id(), &previous, &new, &[]);
        let deactivate = accounts.save_activation(&account, &memberships, &[]);
        // Each one starts first in half of the rounds.
        let (accept, deactivate) = if round % 2 == 0 {
            futures::join!(accept, deactivate)
        } else {
            let (deactivate, accept) = futures::join!(deactivate, accept);
            (accept, deactivate)
        };
        let stored = accounts.find_by_id(account.id()).await.unwrap().unwrap();
        match (accept.unwrap(), deactivate.unwrap()) {
            (TransferOutcome::Saved, SaveOutcome::Stale) => {
                assert_eq!(stored_member(organizations, &new).await, new);
                assert!(stored.is_active());
                (owner, replaced) = (new, None);
            }
            (TransferOutcome::Stale, SaveOutcome::Saved) => {
                assert_eq!(stored_member(organizations, &owner).await, owner);
                assert!(!stored.is_active());
                replaced = Some(transfer.id());
            }
            other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
        }
    }
}

/// A transfer that is not between the members it is saved with, or a
/// handover that does not leave an Admin and an Owner, is an error.
pub async fn a_transfer_of_ownership_with_the_wrong_members_is_an_error<
    O: OrganizationRepository,
>(
    organizations: &O,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await.member;
    let marta = joined(organizations, &ana, "marta").await.member;
    let (transfer, _) = offering(&ana.owner, &luis);
    for (owner, recipient) in [(&ana.owner, &marta), (&marta, &luis)] {
        let result = organizations
            .save_ownership_offer(&transfer, None, owner, recipient, &[])
            .await;
        assert!(result.is_err(), "{result:?}");
    }

    let transfer = save_offer(organizations, &ana.owner, &luis).await;
    let (previous, new, _) = accepted(&transfer, &ana.owner, &luis);
    let demoted = changed(&ana.owner, OrganizationRole::Member);
    for (previous, new) in [(&demoted, &new), (&new, &previous), (&previous, &previous)] {
        let result = organizations
            .save_ownership_handover(transfer.id(), previous, new, &[])
            .await;
        assert!(result.is_err(), "{result:?}");
    }
    assert_eq!(stored_member(organizations, &ana.owner).await, ana.owner);
}

/// Checks that exactly one of two steps at the same time was saved.
fn exactly_one_saved(outcomes: [TransferOutcome; 2], round: usize) -> usize {
    match outcomes {
        [TransferOutcome::Saved, TransferOutcome::Stale] => 0,
        [TransferOutcome::Stale, TransferOutcome::Saved] => 1,
        other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
    }
}

/// Of two offers at the same time one is saved, with its event only.
pub async fn simultaneous_offers_of_ownership_save_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await.member;
    let marta = joined(organizations, &ana, "marta").await.member;
    for round in 0..ROUNDS {
        let before = stored_event_ids().await;
        let (to_luis, luis_event) = offering(&ana.owner, &luis);
        let (to_marta, marta_event) = offering(&ana.owner, &marta);
        let (first, second) = futures::join!(
            organizations.save_ownership_offer(
                &to_luis,
                None,
                &ana.owner,
                &luis,
                std::slice::from_ref(&luis_event)
            ),
            organizations.save_ownership_offer(
                &to_marta,
                None,
                &ana.owner,
                &marta,
                std::slice::from_ref(&marta_event)
            ),
        );
        let saved = exactly_one_saved([first.unwrap(), second.unwrap()], round);
        let (transfer, event) = [(to_luis, luis_event), (to_marta, marta_event)][saved].clone();
        let stored = organizations
            .find_ownership_transfer(ana.organization.id())
            .await
            .unwrap();
        assert_eq!(stored.as_ref(), Some(&transfer));
        assert_eq!(
            sorted(stored_event_ids().await),
            sorted([before, vec![event.id()]].concat())
        );
        let outcome = organizations
            .end_ownership_transfer(transfer.id(), &ana.owner, &[])
            .await
            .unwrap();
        assert_eq!(outcome, TransferOutcome::Saved);
    }
}

/// The recipient accepts while the Owner cancels: exactly one is saved, and
/// there is always exactly one Owner.
pub async fn accepting_and_cancelling_a_transfer_at_once_save_exactly_one<
    O: OrganizationRepository,
>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let mut recipient = joined(organizations, &ana, "luis").await.member;
    let mut owner = ana.owner.clone();
    for round in 0..ROUNDS {
        let transfer = save_offer(organizations, &owner, &recipient).await;
        let before = stored_event_ids().await;
        let (previous, new, handed) = accepted(&transfer, &owner, &recipient);
        let cancelled = transfer.cancel(new_id(), owner.account_id(), later());
        let (accept, cancel) = futures::join!(
            organizations.save_ownership_handover(
                transfer.id(),
                &previous,
                &new,
                std::slice::from_ref(&handed)
            ),
            organizations.end_ownership_transfer(
                transfer.id(),
                &owner,
                std::slice::from_ref(&cancelled)
            ),
        );
        let saved = exactly_one_saved([accept.unwrap(), cancel.unwrap()], round);
        let event = [&handed, &cancelled][saved].id();
        if saved == 0 {
            (owner, recipient) = (new, previous);
        }
        assert_eq!(stored_member(organizations, &owner).await, owner);
        assert_eq!(stored_member(organizations, &recipient).await, recipient);
        assert_eq!(
            sorted(stored_event_ids().await),
            sorted([before, vec![event]].concat())
        );
    }
}

/// The recipient accepts while an Admin expels them: exactly one is saved,
/// so an expelled member is never the Owner.
pub async fn accepting_while_being_expelled_saves_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let marta = joined_admin(organizations, &ana, "marta").await;
    let mut owner = ana.owner.clone();
    let mut replaced = None;
    for round in 0..ROUNDS {
        let luis = joined(organizations, &ana, &format!("luis{round}"))
            .await
            .member;
        let (transfer, offered) = offering(&owner, &luis);
        let outcome = organizations
            .save_ownership_offer(&transfer, replaced, &owner, &luis, &[offered])
            .await
            .unwrap();
        assert_eq!(outcome, TransferOutcome::Saved);
        let before = stored_event_ids().await;
        let (previous, new, handed) = accepted(&transfer, &owner, &luis);
        let (expelled, expulsion) = expelled_by(&luis, marta.account_id());
        let (accept, expel) = futures::join!(
            organizations.save_ownership_handover(
                transfer.id(),
                &previous,
                &new,
                std::slice::from_ref(&handed)
            ),
            organizations.save_member(&expelled, Some(&marta), std::slice::from_ref(&expulsion)),
        );
        let event = match (accept.unwrap(), expel.unwrap()) {
            (TransferOutcome::Saved, SaveMemberOutcome::Stale) => {
                assert_eq!(stored_member(organizations, &new).await, new);
                assert_eq!(stored_member(organizations, &previous).await, previous);
                (owner, replaced) = (new, None);
                handed.id()
            }
            (TransferOutcome::Stale, SaveMemberOutcome::Saved) => {
                assert_eq!(stored_member(organizations, &expelled).await, expelled);
                assert_eq!(stored_member(organizations, &owner).await, owner);
                // It does not count any more, but it is still stored.
                replaced = Some(transfer.id());
                expulsion.id()
            }
            other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
        };
        assert_eq!(
            sorted(stored_event_ids().await),
            sorted([before, vec![event]].concat())
        );
    }
}

/// Another organization of the server, stored behind the ports:
/// `join_another` stores it with ana in it.
async fn another_organization<O: OrganizationRepository>(
    organizations: &O,
    ana: &Founding,
    join_another: impl AsyncFn(AccountId) -> OrganizationId,
) -> Organization {
    let id = join_another(ana.account.id()).await;
    organizations.find_by_id(id).await.unwrap().unwrap()
}

/// The membership of `account` in `organization`, admitted with its code and
/// not saved yet.
fn admitted(organization: &Organization, account: &Account) -> (OrganizationMember, IdentityEvent) {
    organization
        .admit_with_code(organization.team_code(), account.id(), new_id(), later())
        .unwrap()
}

/// An account that exists joins one more organization, with its event, or
/// nothing is saved (E18-2).
pub async fn joining_another_organization_is_saved_whole_or_not_at_all<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
    join_another: impl AsyncFn(AccountId) -> OrganizationId,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let marta = joined(organizations, &ana, "marta").await;
    let other = another_organization(organizations, &ana, join_another).await;
    let code = other.team_code();
    let (member, event) = admitted(&other, &luis.account);
    let events = std::slice::from_ref(&event);
    let before = stored_event_ids().await;

    // With a code the organization does not have.
    let outcome = organizations
        .save_joined_member(&luis.account, &member, &team_code(), events)
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::TeamCodeReplaced));
    // With an account that changed its password since it was read.
    let (changed, _) = password_reset(&luis.account);
    let outcome = organizations
        .save_joined_member(&changed, &member, code, events)
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::Stale));
    // Or that was deactivated.
    let (gone, _) = admitted(&other, &marta.account);
    deactivate(accounts, &marta.account).await;
    let outcome = organizations
        .save_joined_member(&marta.account, &gone, code, &[])
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::Stale));
    // The membership of somebody else, or an event that is already stored.
    let result = organizations
        .save_joined_member(&luis.account, &gone, code, events)
        .await;
    assert!(result.is_err(), "{result:?}");
    let result = organizations
        .save_joined_member(&luis.account, &member, code, &ana.events[..1])
        .await;
    assert!(result.is_err(), "{result:?}");
    let mine = organizations.memberships_of(luis.account.id()).await;
    assert_eq!(mine, Ok(vec![luis.member.clone()]));
    assert_eq!(sorted(stored_event_ids().await), sorted(before.clone()));

    let outcome = organizations
        .save_joined_member(&luis.account, &member, code, events)
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::Saved));
    assert_eq!(stored_member(organizations, &member).await, member);
    assert_eq!(
        stored_member(organizations, &luis.member).await,
        luis.member
    );
    let after = sorted([before, vec![event.id()]].concat());
    assert_eq!(sorted(stored_event_ids().await), after);

    // Whoever has a membership keeps it as it is, also when expelled.
    let mut expelled = member.clone();
    expelled.expel(new_id(), ana.account.id(), later()).unwrap();
    let outcome = organizations.save_member(&expelled, None, &[]).await;
    assert_eq!(outcome, Ok(SaveMemberOutcome::Saved));
    let (again, event) = admitted(&other, &luis.account);
    let outcome = organizations
        .save_joined_member(&luis.account, &again, code, &[event])
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::AlreadyMember));
    assert_eq!(stored_member(organizations, &member).await, expelled);
    assert_eq!(sorted(stored_event_ids().await), after);
}

pub async fn joining_twice_at_once_saves_exactly_one<O: OrganizationRepository>(
    organizations: &O,
    join_another: impl AsyncFn(AccountId) -> OrganizationId,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let other = another_organization(organizations, &ana, join_another).await;
    let code = other.team_code();
    for round in 0..ROUNDS {
        let luis = joined(organizations, &ana, &format!("luis{round}")).await;
        let (one, _) = admitted(&other, &luis.account);
        let (two, _) = admitted(&other, &luis.account);
        let (first, second) = futures::join!(
            organizations.save_joined_member(&luis.account, &one, code, &[]),
            organizations.save_joined_member(&luis.account, &two, code, &[]),
        );
        let mut outcomes = [first.unwrap(), second.unwrap()];
        outcomes.sort_by_key(|outcome| *outcome != JoinOutcome::Saved);
        assert_eq!(outcomes, [JoinOutcome::Saved, JoinOutcome::AlreadyMember]);
    }
}

/// A one-time code never changes the password of whoever works by then in an
/// organization they did not when it was checked (E18-2). One where they were
/// expelled does not count.
pub async fn a_password_is_not_reset_after_joining_another_organization<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    join_another: impl AsyncFn(AccountId) -> OrganizationId,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let other = another_organization(organizations, &ana, join_another).await;
    let (member, _) = admitted(&other, &luis.account);
    let outcome = organizations
        .save_joined_member(&luis.account, &member, other.team_code(), &[])
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::Saved));

    let (reset, _) = password_reset(&luis.account);
    let checked = [luis.member.clone()];
    let outcome = accounts.save_password_reset(&reset, &checked, &[]).await;
    assert_eq!(outcome, Ok(SaveOutcome::Stale));

    // Readmitted since it was checked: it was read as expelled.
    let mut expelled = member.clone();
    expelled.expel(new_id(), ana.account.id(), later()).unwrap();
    let as_expelled = [luis.member.clone(), expelled.clone()];
    let outcome = accounts
        .save_password_reset(&reset, &as_expelled, &[])
        .await;
    assert_eq!(outcome, Ok(SaveOutcome::Stale));
    assert_eq!(
        stored_password(accounts, luis.account.id()).await,
        password_of(&luis.account)
    );

    let outcome = organizations.save_member(&expelled, None, &[]).await;
    assert_eq!(outcome, Ok(SaveMemberOutcome::Saved));
    let outcome = accounts.save_password_reset(&reset, &checked, &[]).await;
    assert_eq!(outcome, Ok(SaveOutcome::Saved));
}

/// The member as it is after leaving, saved with its event.
async fn gone<O: OrganizationRepository>(
    organizations: &O,
    member: &OrganizationMember,
) -> (OrganizationMember, IdentityEvent) {
    let mut left = member.clone();
    let event = left.leave(new_id(), later()).unwrap();
    let outcome = organizations
        .save_member(&left, Some(member), std::slice::from_ref(&event))
        .await;
    assert_eq!(outcome, Ok(SaveMemberOutcome::Saved));
    (left, event)
}

/// The member who left, back with the team code and not saved yet.
fn taken_back(
    organization: &Organization,
    left: &OrganizationMember,
) -> (OrganizationMember, IdentityEvent) {
    let mut member = left.clone();
    let event = organization
        .take_back_with_code(organization.team_code(), &mut member, new_id(), later())
        .unwrap();
    (member, event)
}

/// Who leaves is kept as gone and changes nothing there any more; coming
/// back replaces that same membership, and only while they are gone (E18-9).
pub async fn who_left_comes_back_over_their_membership<O: OrganizationRepository>(
    organizations: &O,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let marta = joined(organizations, &ana, "marta").await;
    let (left, event) = gone(organizations, &luis.member).await;
    assert_eq!(stored_member(organizations, &left).await, left);
    assert!(stored_event_ids().await.contains(&event.id()));

    // Whoever is gone acts on nobody, not even with their own revision.
    let other = changed(&marta.member, OrganizationRole::Admin);
    let outcome = organizations.save_member(&other, Some(&left), &[]).await;
    assert_eq!(outcome, Ok(SaveMemberOutcome::Stale));
    let mut renamed = ana.organization.clone();
    renamed.regenerate_team_code(numbered_team_code(1), new_id(), luis.account.id(), later());
    let outcome = organizations.save_organization(&renamed, &left, &[]).await;
    assert_eq!(outcome, Ok(SaveOrganizationOutcome::Stale));

    let code = ana.organization.team_code();
    let before = stored_event_ids().await;
    // A first membership does not replace the one they have.
    let (first, joined_event) = admitted(&ana.organization, &luis.account);
    let outcome = organizations
        .save_joined_member(&luis.account, &first, code, &[joined_event])
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::AlreadyMember));
    let (back, event) = taken_back(&ana.organization, &left);
    let events = std::slice::from_ref(&event);
    let outcome = organizations
        .save_joined_member(&luis.account, &back, &numbered_team_code(2), events)
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::TeamCodeReplaced));
    assert_eq!(stored_member(organizations, &left).await, left);
    assert_eq!(stored_event_ids().await, before);

    let outcome = organizations
        .save_joined_member(&luis.account, &back, code, events)
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::Saved));
    assert_eq!(stored_member(organizations, &back).await, back);
    assert!(stored_event_ids().await.contains(&event.id()));

    // Already there, or expelled after leaving: nobody comes back.
    let (again, _) = taken_back(&ana.organization, &left);
    let outcome = organizations
        .save_joined_member(&luis.account, &again, code, &[])
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::AlreadyMember));
    let (left, _) = gone(organizations, &back).await;
    let (again, _) = taken_back(&ana.organization, &left);
    let mut expelled = left.clone();
    expelled.expel(new_id(), ana.account.id(), later()).unwrap();
    let outcome = organizations
        .save_member(&expelled, Some(&ana.owner), &[])
        .await;
    assert_eq!(outcome, Ok(SaveMemberOutcome::Saved));
    let outcome = organizations
        .save_joined_member(&luis.account, &again, code, &[])
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::AlreadyMember));
    assert_eq!(stored_member(organizations, &left).await, expelled);
}

/// Of coming back and something else that changes the same person at the
/// same time (coming back in another request, being kept from it, or
/// deactivating the account), exactly one is saved and neither waits for the
/// other forever (E18-9).
pub async fn of_coming_back_and_another_change_exactly_one_is_saved<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let code = ana.organization.team_code();
    for round in 0..ROUNDS * 3 {
        let luis = joined(organizations, &ana, &format!("luis{round}")).await;
        let (left, _) = gone(organizations, &luis.member).await;
        let (back, _) = taken_back(&ana.organization, &left);
        let join = organizations.save_joined_member(&luis.account, &back, code, &[]);
        let mut expelled = left.clone();
        expelled.expel(new_id(), ana.account.id(), later()).unwrap();
        let (off, memberships, _) = deactivated(organizations, &luis.account).await;
        let change = async {
            match round % 3 {
                0 => {
                    let again = organizations
                        .save_joined_member(&luis.account, &back, code, &[])
                        .await;
                    again.unwrap() == JoinOutcome::Saved
                }
                1 => {
                    let outcome = organizations
                        .save_member(&expelled, Some(&ana.owner), &[])
                        .await;
                    outcome.unwrap() == SaveMemberOutcome::Saved
                }
                _ => {
                    let outcome = accounts.save_activation(&off, &memberships, &[]).await;
                    outcome.unwrap() == SaveOutcome::Saved
                }
            }
        };
        // Each one starts first in half of the rounds.
        let (join, changed) = if round % 2 == 0 {
            futures::join!(join, change)
        } else {
            let (change, join) = futures::join!(change, join);
            (join, change)
        };
        let joined = join.unwrap() == JoinOutcome::Saved;
        assert!(joined != changed, "round {round}: {joined} and {changed}");
        let stored = stored_member(organizations, &left).await;
        assert_eq!(stored.is_present(), joined || round % 3 == 0);
    }
}

/// A one-time code never changes the password of whoever left the
/// organization since it was checked; one they had left before does not
/// count (E18-9).
pub async fn a_password_is_not_reset_after_leaving<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    join_another: impl AsyncFn(AccountId) -> OrganizationId,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let (left, _) = gone(organizations, &luis.member).await;
    let (reset, _) = password_reset(&luis.account);
    let checked = [luis.member.clone()];
    let outcome = accounts.save_password_reset(&reset, &checked, &[]).await;
    assert_eq!(outcome, Ok(SaveOutcome::Stale));
    assert_eq!(
        stored_password(accounts, luis.account.id()).await,
        password_of(&luis.account)
    );

    let other = another_organization(organizations, &ana, join_another).await;
    let (member, _) = admitted(&other, &luis.account);
    let outcome = organizations
        .save_joined_member(&luis.account, &member, other.team_code(), &[])
        .await;
    assert_eq!(outcome, Ok(JoinOutcome::Saved));
    let checked = [left, member];
    let outcome = accounts.save_password_reset(&reset, &checked, &[]).await;
    assert_eq!(outcome, Ok(SaveOutcome::Saved));
}

/// Of joining another organization and changing the account at the same time
/// (its password with a code, or deactivating it), exactly one is saved.
pub async fn joining_while_the_account_changes_saves_exactly_one<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    join_another: impl AsyncFn(AccountId) -> OrganizationId,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let other = another_organization(organizations, &ana, join_another).await;
    for round in 0..ROUNDS * 2 {
        let luis = joined(organizations, &ana, &format!("luis{round}")).await;
        let (member, _) = admitted(&other, &luis.account);
        let join = organizations.save_joined_member(&luis.account, &member, other.team_code(), &[]);
        let (reset, _) = password_reset(&luis.account);
        let checked = [luis.member.clone()];
        let (off, memberships, _) = deactivated(organizations, &luis.account).await;
        let change = async {
            if round % 4 < 2 {
                accounts.save_password_reset(&reset, &checked, &[]).await
            } else {
                accounts.save_activation(&off, &memberships, &[]).await
            }
        };
        // Each one starts first in half of the rounds.
        let (join, change) = if round % 2 == 0 {
            futures::join!(join, change)
        } else {
            let (change, join) = futures::join!(change, join);
            (join, change)
        };
        let mine = organizations.memberships_of(luis.account.id()).await;
        match (join.unwrap(), change.unwrap()) {
            (JoinOutcome::Saved, SaveOutcome::Stale) => assert_eq!(mine.unwrap().len(), 2),
            (JoinOutcome::Stale, SaveOutcome::Saved) => assert_eq!(mine.unwrap().len(), 1),
            other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
        }
    }
}

/// One more organization founded by an account that is stored, with its own
/// team code and not saved yet (E18-1).
fn another_founding(
    account: &Account,
    name: &str,
    team_code: TeamCode,
) -> (Organization, OrganizationMember, IdentityEvent) {
    Organization::found(
        OrganizationId::new(new_id()),
        new_id(),
        OrganizationName::new(name).unwrap(),
        team_code,
        account.id(),
        later(),
    )
}

/// A different team code for each number.
fn numbered_team_code(number: usize) -> TeamCode {
    let mut entropy = [0; TeamCode::LENGTH];
    entropy[0] = u8::try_from(number % 16).unwrap();
    entropy[1] = u8::try_from(number / 16).unwrap();
    TeamCode::from_entropy(entropy)
}

/// An account that exists founds one more organization, with its Owner and
/// its event, or nothing is saved (E18-1).
pub async fn founding_another_organization_is_saved_whole_or_not_at_all<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let luis = joined(organizations, &ana, "luis").await;
    let marta = joined(organizations, &ana, "marta").await;
    let (south, owner, event) = another_founding(&luis.account, "Ceiba", another_team_code());
    let events = std::slice::from_ref(&event);
    let before = stored_event_ids().await;

    // With an account that changed its password since it was read.
    let (changed, _) = password_reset(&luis.account);
    let outcome = organizations
        .save_another_founding(&changed, &south, &owner, 5, events)
        .await;
    assert_eq!(outcome, Ok(FoundAnotherOutcome::Stale));
    // Or that was deactivated.
    deactivate(accounts, &marta.account).await;
    let (hers, she, founded) = another_founding(&marta.account, "Sur", another_team_code());
    let outcome = organizations
        .save_another_founding(&marta.account, &hers, &she, 5, &[founded])
        .await;
    assert_eq!(outcome, Ok(FoundAnotherOutcome::Stale));
    // The Owner of somebody else's organization, or of another one.
    let result = organizations
        .save_another_founding(&luis.account, &hers, &she, 5, events)
        .await;
    assert!(result.is_err(), "{result:?}");
    let result = organizations
        .save_another_founding(&luis.account, &hers, &owner, 5, events)
        .await;
    assert!(result.is_err(), "{result:?}");
    // An event that is already stored, or the team code of another one.
    let result = organizations
        .save_another_founding(&luis.account, &south, &owner, 5, &ana.events[..1])
        .await;
    assert!(result.is_err(), "{result:?}");
    let (repeated, he, founded) = another_founding(&luis.account, "Sur", team_code());
    let result = organizations
        .save_another_founding(&luis.account, &repeated, &he, 5, &[founded])
        .await;
    assert!(result.is_err(), "{result:?}");
    let mine = organizations.memberships_of(luis.account.id()).await;
    assert_eq!(mine, Ok(vec![luis.member.clone()]));
    let stored = organizations.find_by_id(south.id()).await.unwrap();
    assert!(stored.is_none());
    assert_eq!(sorted(stored_event_ids().await), sorted(before.clone()));

    let outcome = organizations
        .save_another_founding(&luis.account, &south, &owner, 5, events)
        .await;
    assert_eq!(outcome, Ok(FoundAnotherOutcome::Saved));
    let stored = organizations.find_by_id(south.id()).await.unwrap().unwrap();
    assert_eq!(stored_fields(&stored), stored_fields(&south));
    assert_eq!(stored_member(organizations, &owner).await, owner);
    let kept = stored_member(organizations, &luis.member).await;
    assert_eq!(kept, luis.member);
    let after = sorted([before, vec![event.id()]].concat());
    assert_eq!(sorted(stored_event_ids().await), after);
}

/// Only what a person owns counts, and of several foundings at the same time
/// no more than the ones that fit are saved (E18-1).
pub async fn founding_never_passes_the_limit<O: OrganizationRepository>(organizations: &O) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    let (one, owner, _) = another_founding(&ana.account, "Una", another_team_code());
    for max_owned in [0, 1] {
        // The first one of the server counts for its Owner.
        let outcome = organizations
            .save_another_founding(&ana.account, &one, &owner, max_owned, &[])
            .await;
        assert_eq!(outcome, Ok(FoundAnotherOutcome::TooMany), "{max_owned}");
    }
    let stored = organizations.find_by_id(one.id()).await.unwrap();
    assert!(stored.is_none());

    for round in 0..ROUNDS {
        // A member of one, which does not count.
        let luis = joined(organizations, &ana, &format!("luis{round}")).await;
        let code = |other| numbered_team_code(round * 2 + other);
        let (one, he, _) = another_founding(&luis.account, "Una", code(0));
        let (two, him, _) = another_founding(&luis.account, "Dos", code(1));
        let (first, second) = futures::join!(
            organizations.save_another_founding(&luis.account, &one, &he, 1, &[]),
            organizations.save_another_founding(&luis.account, &two, &him, 1, &[]),
        );
        let mut outcomes = [first.unwrap(), second.unwrap()];
        outcomes.sort_by_key(|outcome| *outcome != FoundAnotherOutcome::Saved);
        let expected = [FoundAnotherOutcome::Saved, FoundAnotherOutcome::TooMany];
        assert_eq!(outcomes, expected, "round {round}");
        let mine = organizations.memberships_of(luis.account.id()).await;
        assert_eq!(mine.unwrap().len(), 2, "round {round}");
    }
}

/// Of founding an organization and changing the account at the same time (its
/// password with a code, or deactivating it), exactly one is saved: nobody
/// else sets the password of an Owner, and no Owner is left deactivated.
pub async fn founding_another_while_the_account_changes_saves_exactly_one<
    O: OrganizationRepository,
    A: AccountRepository,
>(
    organizations: &O,
    accounts: &A,
) {
    let ana = founding("ana", "Ceiba", team_code());
    found(organizations, &ana).await;
    for round in 0..ROUNDS * 2 {
        let luis = joined(organizations, &ana, &format!("luis{round}")).await;
        let (south, owner, _) = another_founding(&luis.account, "Sur", numbered_team_code(round));
        let founding = organizations.save_another_founding(&luis.account, &south, &owner, 5, &[]);
        let (reset, _) = password_reset(&luis.account);
        let checked = [luis.member.clone()];
        let (off, memberships, _) = deactivated(organizations, &luis.account).await;
        let change = async {
            if round % 4 < 2 {
                accounts.save_password_reset(&reset, &checked, &[]).await
            } else {
                accounts.save_activation(&off, &memberships, &[]).await
            }
        };
        // Each one starts first in half of the rounds.
        let (founding, change) = if round % 2 == 0 {
            futures::join!(founding, change)
        } else {
            let (change, founding) = futures::join!(change, founding);
            (founding, change)
        };
        let mine = organizations.memberships_of(luis.account.id()).await;
        match (founding.unwrap(), change.unwrap()) {
            (FoundAnotherOutcome::Saved, SaveOutcome::Stale) => {
                assert_eq!(mine.unwrap().len(), 2);
            }
            (FoundAnotherOutcome::Stale, SaveOutcome::Saved) => {
                assert_eq!(mine.unwrap().len(), 1);
            }
            other => panic!("round {round}: expected one saved and one stale, got {other:?}"),
        }
    }
}
