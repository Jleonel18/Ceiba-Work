//! Contract of [`AccountRepository`]: what every adapter must do, whatever
//! its storage.
//!
//! Each function is one case and expects an **empty** repository. An adapter
//! honours the port when it passes all of them; [`check_all`] runs them in a
//! row. The cases with two operations "at the same time" start both before
//! awaiting either, so an adapter that checks and saves in two steps fails.

use std::future::Future;

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{AccountRepository, SaveFirstOutcome, SaveOutcome};
use crate::domain::{Account, AccountId, PasswordHash, ServerRole, Username};

/// A brand-new account, not saved yet, with its own identifier.
fn account(username: &str, server_role: ServerRole) -> Account {
    let (account, _event) = Account::register(
        AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
        Username::new(username).unwrap(),
        PasswordHash::new(format!("hash-of-{username}")),
        server_role,
        Timestamp::UNIX_EPOCH,
    );
    account
}

fn username(text: &str) -> Username {
    Username::new(text).unwrap()
}

/// Runs every case, each against a fresh repository from `new_repository`.
pub async fn check_all<R, F, Fut>(new_repository: F)
where
    R: AccountRepository,
    F: Fn() -> Fut,
    Fut: Future<Output = R>,
{
    an_empty_repository_has_no_accounts(&new_repository().await).await;
    a_saved_account_is_found_by_username_with_all_its_data(&new_repository().await).await;
    save_first_saves_into_an_empty_repository(&new_repository().await).await;
    save_first_refuses_when_an_account_exists(&new_repository().await).await;
    simultaneous_save_first_saves_exactly_one(&new_repository().await).await;
    save_refuses_a_username_taken_by_another_account(&new_repository().await).await;
    simultaneous_saves_of_one_username_save_exactly_one(&new_repository().await).await;
    saving_the_same_account_again_updates_it(&new_repository().await).await;
}

pub async fn an_empty_repository_has_no_accounts<R: AccountRepository>(accounts: &R) {
    assert_eq!(accounts.count().await.unwrap(), 0);
    let found = accounts.find_by_username(&username("ana")).await.unwrap();
    assert!(found.is_none());
}

pub async fn a_saved_account_is_found_by_username_with_all_its_data<R: AccountRepository>(
    accounts: &R,
) {
    let ana = account("ana", ServerRole::Admin);
    let luis = account("luis", ServerRole::User);
    assert_eq!(accounts.save(&ana).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(accounts.save(&luis).await.unwrap(), SaveOutcome::Saved);

    for saved in [&ana, &luis] {
        let found = accounts
            .find_by_username(saved.username())
            .await
            .unwrap()
            .expect("the saved account is found");
        assert_eq!(found.id(), saved.id());
        assert_eq!(found.username(), saved.username());
        assert_eq!(found.password_hash(), saved.password_hash());
        assert_eq!(found.server_role(), saved.server_role());
        assert_eq!(found.is_active(), saved.is_active());
    }
    assert_eq!(accounts.count().await.unwrap(), 2);
}

pub async fn save_first_saves_into_an_empty_repository<R: AccountRepository>(accounts: &R) {
    let ana = account("ana", ServerRole::Admin);
    assert_eq!(
        accounts.save_first(&ana).await.unwrap(),
        SaveFirstOutcome::Saved
    );
    let found = accounts.find_by_username(ana.username()).await.unwrap();
    assert_eq!(found.map(|a| a.id()), Some(ana.id()));
}

pub async fn save_first_refuses_when_an_account_exists<R: AccountRepository>(accounts: &R) {
    accounts
        .save(&account("ana", ServerRole::Admin))
        .await
        .unwrap();

    let luis = account("luis", ServerRole::Admin);
    assert_eq!(
        accounts.save_first(&luis).await.unwrap(),
        SaveFirstOutcome::NotFirst
    );
    assert_eq!(accounts.count().await.unwrap(), 1);
    let found = accounts.find_by_username(luis.username()).await.unwrap();
    assert!(found.is_none());
}

pub async fn simultaneous_save_first_saves_exactly_one<R: AccountRepository>(accounts: &R) {
    let ana = account("ana", ServerRole::Admin);
    let luis = account("luis", ServerRole::Admin);

    let (first, second) = futures::join!(accounts.save_first(&ana), accounts.save_first(&luis));

    let mut outcomes = [first.unwrap(), second.unwrap()];
    outcomes.sort_by_key(|outcome| *outcome == SaveFirstOutcome::NotFirst);
    assert_eq!(
        outcomes,
        [SaveFirstOutcome::Saved, SaveFirstOutcome::NotFirst]
    );
    assert_eq!(accounts.count().await.unwrap(), 1);
}

pub async fn save_refuses_a_username_taken_by_another_account<R: AccountRepository>(accounts: &R) {
    let original = account("ana", ServerRole::Admin);
    accounts.save(&original).await.unwrap();

    let impostor = account("ana", ServerRole::User);
    assert_eq!(
        accounts.save(&impostor).await.unwrap(),
        SaveOutcome::UsernameTaken
    );

    // The account that already had the username is untouched.
    assert_eq!(accounts.count().await.unwrap(), 1);
    let found = accounts
        .find_by_username(original.username())
        .await
        .unwrap();
    assert_eq!(found.map(|a| a.id()), Some(original.id()));
}

pub async fn simultaneous_saves_of_one_username_save_exactly_one<R: AccountRepository>(
    accounts: &R,
) {
    let one = account("luis", ServerRole::User);
    let other = account("luis", ServerRole::User);
    assert_ne!(one.id(), other.id());

    let (first, second) = futures::join!(accounts.save(&one), accounts.save(&other));

    let mut outcomes = [first.unwrap(), second.unwrap()];
    outcomes.sort_by_key(|outcome| *outcome == SaveOutcome::UsernameTaken);
    assert_eq!(outcomes, [SaveOutcome::Saved, SaveOutcome::UsernameTaken]);
    assert_eq!(accounts.count().await.unwrap(), 1);
}

pub async fn saving_the_same_account_again_updates_it<R: AccountRepository>(accounts: &R) {
    let ana = account("ana", ServerRole::Admin);
    assert_eq!(accounts.save(&ana).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(accounts.save(&ana).await.unwrap(), SaveOutcome::Saved);
    assert_eq!(accounts.count().await.unwrap(), 1);
}
