//! The in-memory account repository honours the contract of its port. The
//! SQL adapters run the same cases in their own crate.

use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_kernel::Id;
use futures::executor::block_on;

fn stored_event_ids(accounts: &InMemoryAccountRepository) -> impl AsyncFn() -> Vec<Id> {
    async || accounts.stored_events().iter().map(|e| e.id()).collect()
}

#[test]
fn an_empty_repository_has_no_accounts() {
    block_on(contract::an_empty_repository_has_no_accounts(
        &InMemoryAccountRepository::default(),
    ));
}

#[test]
fn save_never_creates_an_account() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::save_never_creates_an_account(
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_saved_account_is_found_by_username_with_all_its_data() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_saved_account_is_found_by_username_with_all_its_data(
            &accounts.organizations(),
            &accounts,
        ),
    );
}

#[test]
fn a_saved_account_is_found_by_id() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_saved_account_is_found_by_id(
        &accounts.organizations(),
        &accounts,
    ));
}

#[test]
fn accounts_are_found_by_their_ids() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::accounts_are_found_by_their_ids(
        &accounts.organizations(),
        &accounts,
    ));
}

#[test]
fn save_refuses_an_email_taken_by_another_account() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::save_refuses_an_email_taken_by_another_account(
        &accounts.organizations(),
        &accounts,
    ));
}

#[test]
fn saving_the_same_account_again_updates_it() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::saving_the_same_account_again_updates_it(
        &accounts.organizations(),
        &accounts,
    ));
}

#[test]
fn a_changed_password_is_stored_with_its_event() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_changed_password_is_stored_with_its_event(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_copy_read_before_a_password_change_does_not_overwrite_it() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_copy_read_before_a_password_change_does_not_overwrite_it(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn simultaneous_password_changes_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::simultaneous_password_changes_save_exactly_one(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn the_events_are_stored_with_the_account() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_events_are_stored_with_the_account(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_refused_save_stores_no_event() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_refused_save_stores_no_event(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_event_that_cannot_be_stored_leaves_the_account_as_it_was() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_event_that_cannot_be_stored_leaves_the_account_as_it_was(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}
