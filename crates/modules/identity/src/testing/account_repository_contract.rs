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
//! `OrganizationRepository`; here they are saved on their own, which the
//! port allows, to test the account alone.

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{AccountRepository, SaveOutcome};
use crate::domain::{Account, AccountId, Email, IdentityEvent, PasswordHash, SessionId, Username};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.123Z").unwrap()
}

/// A brand-new account, not saved yet, and the event of its registration.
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

pub async fn an_empty_repository_has_no_accounts<R: AccountRepository>(accounts: &R) {
    let found = accounts.find_by_username(&username("ana")).await.unwrap();
    assert!(found.is_none());
    let nobody = AccountId::new(Id::new_v7(now()));
    assert!(accounts.find_by_id(nobody).await.unwrap().is_none());
    assert!(accounts.find_by_ids(&[nobody]).await.unwrap().is_empty());
}

pub async fn a_saved_account_is_found_by_username_with_all_its_data<R: AccountRepository>(
    accounts: &R,
) {
    let ana = account("ana");
    let luis = account("luis");
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(accounts.save(&luis, &[]).await.unwrap(), SaveOutcome::Saved);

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

pub async fn a_saved_account_is_found_by_id<R: AccountRepository>(accounts: &R) {
    let ana = account("ana");
    let luis = account("luis");
    accounts.save(&ana, &[]).await.unwrap();
    accounts.save(&luis, &[]).await.unwrap();

    let found = accounts.find_by_id(luis.id()).await.unwrap();
    assert_eq!(found.map(|a| a.username().clone()), Some(username("luis")));

    let nobody = AccountId::new(Id::new_v7(now()));
    assert!(accounts.find_by_id(nobody).await.unwrap().is_none());
}

pub async fn accounts_are_found_by_their_ids<R: AccountRepository>(accounts: &R) {
    let ana = account("ana");
    let luis = account("luis");
    let marta = account("marta");
    for saved in [&ana, &luis, &marta] {
        accounts.save(saved, &[]).await.unwrap();
    }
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

pub async fn save_refuses_a_username_taken_by_another_account<R: AccountRepository>(accounts: &R) {
    let original = account("ana");
    accounts.save(&original, &[]).await.unwrap();

    let impostor = account("ana");
    assert_eq!(
        accounts.save(&impostor, &[]).await.unwrap(),
        SaveOutcome::UsernameTaken
    );

    // The account that already had the username is untouched.
    assert_eq!(stored_count(accounts, &[impostor.id()]).await, 0);
    let found = accounts
        .find_by_username(original.username())
        .await
        .unwrap();
    assert_eq!(found.map(|a| a.id()), Some(original.id()));
}

pub async fn save_refuses_an_email_taken_by_another_account<R: AccountRepository>(accounts: &R) {
    let ana = account("ana");
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);

    let (other, _) = Account::register(
        AccountId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        username("luis"),
        Email::new("ANA@ejemplo.com").unwrap(),
        PasswordHash::new("hash-of-luis"),
        now(),
    );
    assert_eq!(
        accounts.save(&other, &[]).await.unwrap(),
        SaveOutcome::EmailTaken
    );
    assert_eq!(stored_count(accounts, &[ana.id(), other.id()]).await, 1);
}

pub async fn a_taken_username_is_reported_before_a_taken_email<R: AccountRepository>(accounts: &R) {
    let ana = account("ana");
    accounts.save(&ana, &[]).await.unwrap();
    // Same username and same email as ana, another account.
    let twin = account("ana");
    assert_eq!(
        accounts.save(&twin, &[]).await.unwrap(),
        SaveOutcome::UsernameTaken
    );
}

pub async fn simultaneous_saves_of_one_username_save_exactly_one<R: AccountRepository>(
    accounts: &R,
) {
    let (one, one_registered) = registration("luis");
    let (other, other_registered) = registration("luis");
    assert_ne!(one.id(), other.id());

    let (first, second) = futures::join!(
        accounts.save(&one, std::slice::from_ref(&one_registered)),
        accounts.save(&other, std::slice::from_ref(&other_registered)),
    );

    let mut outcomes = [first.unwrap(), second.unwrap()];
    outcomes.sort_by_key(|outcome| *outcome == SaveOutcome::UsernameTaken);
    assert_eq!(outcomes, [SaveOutcome::Saved, SaveOutcome::UsernameTaken]);
    assert_eq!(stored_count(accounts, &[one.id(), other.id()]).await, 1);
}

pub async fn saving_the_same_account_again_updates_it<R: AccountRepository>(accounts: &R) {
    let ana = account("ana");
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(stored_count(accounts, &[ana.id()]).await, 1);
}

pub async fn a_changed_password_is_stored_with_its_event<R: AccountRepository>(
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let mut ana = account("ana");
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);

    let later = later();
    let changed = change_password(&mut ana, "another-hash");
    let outcome = accounts
        .save(&ana, std::slice::from_ref(&changed))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);

    let found = accounts.find_by_id(ana.id()).await.unwrap().unwrap();
    assert_eq!(found.password_hash(), &PasswordHash::new("another-hash"));
    assert_eq!(found.credential_version(), 2);
    assert_eq!(found.updated_at(), later);
    assert_eq!(found.created_at(), now());
    assert_eq!(stored_event_ids().await, [changed.id()]);
}

pub async fn a_copy_read_before_a_password_change_does_not_overwrite_it<R: AccountRepository>(
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = account("ana");
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);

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
    assert_eq!(found.password_hash(), &PasswordHash::new("first-hash"));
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

pub async fn simultaneous_password_changes_save_exactly_one<R: AccountRepository>(
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let ana = account("ana");
    assert_eq!(accounts.save(&ana, &[]).await.unwrap(), SaveOutcome::Saved);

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

pub async fn the_events_are_stored_with_the_account<R: AccountRepository>(
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    assert_eq!(stored_event_ids().await, []);

    let (ana, ana_registered) = registration("ana");
    let outcome = accounts
        .save(&ana, std::slice::from_ref(&ana_registered))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    assert_eq!(stored_event_ids().await, [ana_registered.id()]);

    let (luis, luis_registered) = registration("luis");
    let outcome = accounts
        .save(&luis, std::slice::from_ref(&luis_registered))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    assert_eq!(
        sorted(stored_event_ids().await),
        sorted(vec![ana_registered.id(), luis_registered.id()])
    );
}

pub async fn a_refused_save_stores_no_event<R: AccountRepository>(
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (ana, ana_registered) = registration("ana");
    accounts
        .save(&ana, std::slice::from_ref(&ana_registered))
        .await
        .unwrap();

    // Username already taken.
    let (impostor, impostor_registered) = registration("ana");
    let outcome = accounts
        .save(&impostor, std::slice::from_ref(&impostor_registered))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::UsernameTaken);

    assert_eq!(stored_event_ids().await, [ana_registered.id()]);
}

/// The heart of the transaction: an event that cannot be stored (here, one
/// whose identifier is repeated) takes the account down with it.
pub async fn an_event_that_cannot_be_stored_leaves_no_account<R: AccountRepository>(
    accounts: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (ana, ana_registered) = registration("ana");
    let twice = [ana_registered.clone(), ana_registered.clone()];
    assert!(accounts.save(&ana, &twice).await.is_err());
    assert_eq!(stored_count(accounts, &[ana.id()]).await, 0);
    assert_eq!(stored_event_ids().await, []);

    accounts
        .save(&ana, std::slice::from_ref(&ana_registered))
        .await
        .unwrap();

    // An event that is already stored, attached to another account.
    let luis = account("luis");
    assert!(
        accounts
            .save(&luis, std::slice::from_ref(&ana_registered))
            .await
            .is_err()
    );
    let found = accounts.find_by_username(luis.username()).await.unwrap();
    assert!(found.is_none());
    assert_eq!(stored_count(accounts, &[ana.id(), luis.id()]).await, 1);
    assert_eq!(stored_event_ids().await, [ana_registered.id()]);
}
