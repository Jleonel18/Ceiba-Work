//! The in-memory account repository honours the contract of its port. The
//! SQL adapters run the same cases in their own crate.

use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_identity::testing::account_repository_contract as contract;
use futures::executor::block_on;

fn repository() -> InMemoryAccountRepository {
    InMemoryAccountRepository::default()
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

/// Guards `check_all` itself, which is what the other adapters may call.
#[test]
fn check_all_runs_every_case() {
    block_on(contract::check_all(|| async { repository() }));
}
