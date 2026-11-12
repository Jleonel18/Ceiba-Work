//! The in-memory account repository honours the contract of its port. The
//! SQL adapters run the same cases in their own crate.

use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_kernel::Id;
use futures::executor::block_on;

fn repository() -> InMemoryAccountRepository {
    InMemoryAccountRepository::default()
}

fn stored_event_ids(accounts: &InMemoryAccountRepository) -> impl AsyncFn() -> Vec<Id> {
    async || accounts.stored_events().iter().map(|e| e.id()).collect()
}

#[test]
fn an_empty_repository_has_no_accounts() {
    block_on(contract::an_empty_repository_has_no_accounts(&repository()));
}

#[test]
fn a_saved_account_is_found_by_username_with_all_its_data() {
    block_on(contract::a_saved_account_is_found_by_username_with_all_its_data(&repository()));
}

#[test]
fn save_first_saves_into_an_empty_repository() {
    block_on(contract::save_first_saves_into_an_empty_repository(
        &repository(),
    ));
}

#[test]
fn save_first_refuses_when_an_account_exists() {
    block_on(contract::save_first_refuses_when_an_account_exists(
        &repository(),
    ));
}

#[test]
fn simultaneous_save_first_saves_exactly_one() {
    block_on(contract::simultaneous_save_first_saves_exactly_one(
        &repository(),
    ));
}

#[test]
fn save_refuses_a_username_taken_by_another_account() {
    block_on(contract::save_refuses_a_username_taken_by_another_account(
        &repository(),
    ));
}

#[test]
fn simultaneous_saves_of_one_username_save_exactly_one() {
    block_on(contract::simultaneous_saves_of_one_username_save_exactly_one(&repository()));
}

#[test]
fn saving_the_same_account_again_updates_it() {
    block_on(contract::saving_the_same_account_again_updates_it(
        &repository(),
    ));
}

#[test]
fn a_changed_password_is_stored_with_its_event() {
    let accounts = repository();
    block_on(contract::a_changed_password_is_stored_with_its_event(
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_copy_read_before_a_password_change_does_not_overwrite_it() {
    let accounts = repository();
    block_on(
        contract::a_copy_read_before_a_password_change_does_not_overwrite_it(
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn simultaneous_password_changes_save_exactly_one() {
    let accounts = repository();
    block_on(contract::simultaneous_password_changes_save_exactly_one(
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn the_events_are_stored_with_the_account() {
    let accounts = repository();
    block_on(contract::the_events_are_stored_with_the_account(
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_refused_save_stores_no_event() {
    let accounts = repository();
    block_on(contract::a_refused_save_stores_no_event(
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_event_that_cannot_be_stored_leaves_no_account() {
    let accounts = repository();
    block_on(contract::an_event_that_cannot_be_stored_leaves_no_account(
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn every_account_is_listed() {
    block_on(contract::every_account_is_listed(&repository()));
}

#[test]
fn save_refuses_an_email_taken_by_another_account() {
    block_on(contract::save_refuses_an_email_taken_by_another_account(
        &repository(),
    ));
}

#[test]
fn a_taken_username_is_reported_before_a_taken_email() {
    block_on(contract::a_taken_username_is_reported_before_a_taken_email(
        &repository(),
    ));
}

#[test]
fn a_saved_account_is_found_by_id() {
    block_on(contract::a_saved_account_is_found_by_id(&repository()));
}

#[test]
fn the_team_code_is_stored_with_the_first_account() {
    block_on(contract::the_team_code_is_stored_with_the_first_account(
        &repository(),
    ));
}
