//! Contract of [`AccountRepository`]: what every adapter must do, whatever
//! its storage.
//!
//! Each function is one case and expects an **empty** repository. An adapter
//! honours the port when it passes all of them. The cases with two
//! operations "at the same time" start both before awaiting either, so an
//! adapter that checks and saves in two steps fails.
//!
//! The port has no way to read events back, so the cases about events take
//! `stored_event_ids`: a function of the test that reads, straight from the
//! storage, the identifiers of every event stored so far.
//!
//! Accounts are born with their first membership through
//! `OrganizationRepository`, so the cases store the accounts they need
//! there, with no event, and test here how their changes are saved. Whether
//! a username or an email is taken when an account is born is part of the
//! contract of that port.

use ceiba_kernel::{Id, Timestamp};

use super::seed::store_account;
use crate::application::ports::{AccountRepository, OrganizationRepository, SaveOutcome};
use crate::domain::{Account, AccountId, Email, IdentityEvent, PasswordHash, SessionId, Username};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z").unwrap()
}

/// A brand-new account, not stored yet, and the event of its registration.
fn registration(username: &str) -> (Account, IdentityEvent) {
    Account::register(
        AccountId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        now(),
    )
}

/// A brand-new account whose events do not matter to the case.
fn account(username: &str) -> Account {
    registration(username).0
}

/// After [`now`], also with milliseconds.
fn later() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-12T09:30:00.456Z").unwrap()
}

/// Changes the password of this copy of the account, not saved yet.
fn change_password(account: &mut Account, new_hash: &str) -> IdentityEvent {
    account.change_password(
        Id::new_v7(later()),
        PasswordHash::new(new_hash),
        SessionId::new(Id::new_v7(later())),
        later(),
    )
}

fn username(text: &str) -> Username {
    Username::new(text).unwrap()
}

fn sorted(mut ids: Vec<Id>) -> Vec<Id> {
    ids.sort();
    ids
}

/// How many of these accounts are stored.
async fn stored_count<R: AccountRepository>(accounts: &R, ids: &[AccountId]) -> usize {
    accounts.find_by_ids(ids).await.unwrap().len()
}

/// A stored account, with a membership.
async fn stored<O: OrganizationRepository>(organizations: &O, username: &str) -> Account {
    let account = account(username);
    store_account(organizations, &account).await;
    account
}

/// The same account with another email: no use case changes it yet, but the
/// port saves it.
fn with_email(account: &Account, email: &str) -> Account {
    Account::restore(
        account.id(),
        account.username().clone(),
        Some(Email::new(email).unwrap()),
        account.password_hash().cloned(),
        account.credential_version(),
        account.is_active(),
        account.created_at(),
        later(),
    )
}

pub async fn an_empty_repository_has_no_accounts<R: AccountRepository>(accounts: &R) {
    let found = accounts.find_by_username(&username("ana")).await.unwrap();
    assert!(found.is_none());
    let nobody = AccountId::new(Id::new_v7(now()));
    assert!(accounts.find_by_id(nobody).await.unwrap().is_none());
    assert!(accounts.find_by_ids(&[nobody]).await.unwrap().is_empty());
    assert!(accounts.find_local().await.unwrap().is_none());
}

pub async fn a_saved_account_is_found_by_username_with_all_its_data<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
) {
    let ana = stored(organizations, "ana").await;
    let luis = stored(organizations, "luis").await;

    for saved in [&ana, &luis] {
        let found = accounts
            .find_by_username(saved.username())
            .await
            .unwrap()
            .expect("the saved account is found");
        assert_eq!(found.id(), saved.id());
        assert_eq!(found.username(), saved.username());
        assert_eq!(found.email(), saved.email());
        assert_eq!(found.password_hash(), saved.password_hash());
        assert_eq!(found.credential_version(), saved.credential_version());
        assert_eq!(found.is_active(), saved.is_active());
        assert_eq!(found.created_at(), saved.created_at());
        assert_eq!(found.updated_at(), saved.updated_at());
    }
}

pub async fn a_saved_account_is_found_by_id<O: OrganizationRepository, R: AccountRepository>(
    organizations: &O,
    accounts: &R,
) {
    stored(organizations, "ana").await;
    let luis = stored(organizations, "luis").await;

    let found = accounts.find_by_id(luis.id()).await.unwrap();
    assert_eq!(found.map(|a| a.username().clone()), Some(username("luis")));

    let nobody = AccountId::new(Id::new_v7(now()));
    assert!(accounts.find_by_id(nobody).await.unwrap().is_none());

    // Accounts with a password are never the local account (D63).
    assert!(accounts.find_local().await.unwrap().is_none());
}

pub async fn accounts_are_found_by_their_ids<O: OrganizationRepository, R: AccountRepository>(
    organizations: &O,
    accounts: &R,
) {
    let ana = stored(organizations, "ana").await;
    let luis = stored(organizations, "luis").await;
    stored(organizations, "marta").await;
    let nobody = AccountId::new(Id::new_v7(now()));

    let found = accounts
        .find_by_ids(&[luis.id(), nobody, ana.id()])
        .await
        .unwrap();
    let mut found: Vec<_> = found
        .iter()
        .map(|a| {
            (
                a.username().as_str().to_owned(),
                a.email().map(|e| e.as_str().to_owned()),
            )
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            ("ana".to_owned(), Some("ana@ejemplo.com".to_owned())),
            ("luis".to_owned(), Some("luis@ejemplo.com".to_owned())),
        ]
    );
    assert!(accounts.find_by_ids(&[]).await.unwrap().is_empty());
}

/// An account is born with its first membership, never here: saving one
/// that is not stored saves nothing, not even its events.
pub async fn save_never_creates_an_account<R: AccountRepository>(
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (ana, registered) = registration("ana");
    let outcome = accounts
        .save(&ana, std::slice::from_ref(&registered))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Stale);
    assert!(
        accounts
            .find_by_username(ana.username())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(stored_event_ids().await, []);
}

pub async fn save_refuses_an_email_taken_by_another_account<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
) {
    stored(organizations, "ana").await;
    let luis = stored(organizations, "luis").await;

    let changed = with_email(&luis, "ANA@ejemplo.com");
    assert_eq!(
        accounts.save(&changed, &[]).await.unwrap(),
        SaveOutcome::EmailTaken
    );
    let found = accounts.find_by_id(luis.id()).await.unwrap().unwrap();
    assert_eq!(found.email(), luis.email());

    // An email nobody has is saved.
    let changed = with_email(&luis, "luis@otro.com");
    assert_eq!(
        accounts.save(&changed, &[]).await.unwrap(),
        SaveOutcome::Saved
    );
    let found = accounts.find_by_id(luis.id()).await.unwrap().unwrap();
    assert_eq!(found.email(), changed.email());
}

pub async fn saving_the_same_account_again_updates_it<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
) {
    let ana = stored(organizations, "ana").await;
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(stored_count(accounts, &[ana.id()]).await, 1);
}

pub async fn a_changed_password_is_stored_with_its_event<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let mut ana = stored(organizations, "ana").await;

    let later = later();
    let changed = change_password(&mut ana, "another-hash");
    let outcome = accounts
        .save(&ana, std::slice::from_ref(&changed))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);

    let found = accounts.find_by_id(ana.id()).await.unwrap().unwrap();
    assert_eq!(
        found.password_hash(),
        Some(&PasswordHash::new("another-hash"))
    );
    assert_eq!(found.credential_version(), 2);
    assert_eq!(found.updated_at(), later);
    assert_eq!(found.created_at(), now());
    assert_eq!(stored_event_ids().await, [changed.id()]);
}

pub async fn a_copy_read_before_a_password_change_does_not_overwrite_it<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = stored(organizations, "ana").await;

    // Two copies of the same stored account, each with its own new password.
    let mut first = ana.clone();
    let mut second = ana.clone();
    let first_changed = change_password(&mut first, "first-hash");
    let second_changed = change_password(&mut second, "second-hash");

    let outcome = accounts
        .save(&first, std::slice::from_ref(&first_changed))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    let outcome = accounts
        .save(&second, std::slice::from_ref(&second_changed))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Stale);
    // Nor does the copy from before any change.
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Stale);

    let found = accounts.find_by_id(ana.id()).await.unwrap().unwrap();
    assert_eq!(
        found.password_hash(),
        Some(&PasswordHash::new("first-hash"))
    );
    assert_eq!(found.credential_version(), 2);
    assert_eq!(stored_event_ids().await, [first_changed.id()]);

    // The copy that is up to date can change the password again.
    let mut current = found;
    change_password(&mut current, "third-hash");
    assert_eq!(
        accounts.save(&current, &[]).await.unwrap(),
        SaveOutcome::Saved
    );
}

pub async fn simultaneous_password_changes_save_exactly_one<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = stored(organizations, "ana").await;

    let mut first = ana.clone();
    let mut second = ana.clone();
    let first_changed = change_password(&mut first, "first-hash");
    let second_changed = change_password(&mut second, "second-hash");

    let (first_outcome, second_outcome) = futures::join!(
        accounts.save(&first, std::slice::from_ref(&first_changed)),
        accounts.save(&second, std::slice::from_ref(&second_changed)),
    );
    let outcomes = [first_outcome.unwrap(), second_outcome.unwrap()];
    let (winner, event) = match outcomes {
        [SaveOutcome::Saved, SaveOutcome::Stale] => (first, first_changed),
        [SaveOutcome::Stale, SaveOutcome::Saved] => (second, second_changed),
        other => panic!("expected one saved and one stale, got {other:?}"),
    };

    let found = accounts.find_by_id(ana.id()).await.unwrap().unwrap();
    assert_eq!(found.password_hash(), winner.password_hash());
    assert_eq!(found.credential_version(), 2);
    assert_eq!(stored_event_ids().await, [event.id()]);
}

pub async fn the_events_are_stored_with_the_account<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let mut ana = stored(organizations, "ana").await;
    let mut luis = stored(organizations, "luis").await;
    assert_eq!(stored_event_ids().await, []);

    let ana_changed = change_password(&mut ana, "ana-hash");
    let outcome = accounts
        .save(&ana, std::slice::from_ref(&ana_changed))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    assert_eq!(stored_event_ids().await, [ana_changed.id()]);

    let luis_changed = change_password(&mut luis, "luis-hash");
    let outcome = accounts
        .save(&luis, std::slice::from_ref(&luis_changed))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted(vec![ana_changed.id(), luis_changed.id()])
    );
}

pub async fn a_refused_save_stores_no_event<O: OrganizationRepository, R: AccountRepository>(
    organizations: &O,
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = stored(organizations, "ana").await;
    let mut first = ana.clone();
    let first_changed = change_password(&mut first, "first-hash");
    accounts
        .save(&first, std::slice::from_ref(&first_changed))
        .await
        .unwrap();

    // A stale copy.
    let mut stale = ana.clone();
    let stale_changed = change_password(&mut stale, "stale-hash");
    let outcome = accounts
        .save(&stale, std::slice::from_ref(&stale_changed))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Stale);

    // An email already taken.
    let luis = stored(organizations, "luis").await;
    let mut changed = with_email(&luis, "ana@ejemplo.com");
    let changed_event = change_password(&mut changed, "luis-hash");
    let outcome = accounts
        .save(&changed, std::slice::from_ref(&changed_event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::EmailTaken);
    let stored_luis = accounts.find_by_id(luis.id()).await.unwrap().unwrap();
    assert_eq!(stored_luis.password_hash(), luis.password_hash());
    assert_eq!(stored_luis.credential_version(), luis.credential_version());

    assert_eq!(stored_event_ids().await, [first_changed.id()]);
}

/// The heart of the transaction: an event that cannot be stored (here, one
/// whose identifier is repeated) takes the change of the account down with
/// it.
pub async fn an_event_that_cannot_be_stored_leaves_the_account_as_it_was<
    O: OrganizationRepository,
    R: AccountRepository,
>(
    organizations: &O,
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = stored(organizations, "ana").await;
    let mut changed = ana.clone();
    let event = change_password(&mut changed, "another-hash");
    let twice = [event.clone(), event.clone()];
    assert!(accounts.save(&changed, &twice).await.is_err());
    let found = accounts.find_by_id(ana.id()).await.unwrap().unwrap();
    assert_eq!(found.password_hash(), ana.password_hash());
    assert_eq!(found.credential_version(), ana.credential_version());
    assert_eq!(stored_event_ids().await, []);

    accounts
        .save(&changed, std::slice::from_ref(&event))
        .await
        .unwrap();

    // An event that is already stored, attached to another change.
    let luis = stored(organizations, "luis").await;
    let mut luis_changed = luis.clone();
    change_password(&mut luis_changed, "luis-hash");
    assert!(
        accounts
            .save(&luis_changed, std::slice::from_ref(&event))
            .await
            .is_err()
    );
    let found = accounts.find_by_id(luis.id()).await.unwrap().unwrap();
    assert_eq!(found.password_hash(), luis.password_hash());
    assert_eq!(stored_event_ids().await, [event.id()]);
}
