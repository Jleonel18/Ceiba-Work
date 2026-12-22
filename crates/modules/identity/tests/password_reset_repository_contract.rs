//! The in-memory repository of codes to reset a password honours the
//! contract of its port. The SQL adapters run the same cases in their crate.

use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_identity::testing::password_reset_repository_contract as contract;
use ceiba_kernel::Id;
use futures::executor::block_on;

fn stored_event_ids(accounts: &InMemoryAccountRepository) -> impl AsyncFn() -> Vec<Id> {
    async || accounts.stored_events().iter().map(|e| e.id()).collect()
}

#[test]
fn a_saved_code_is_found_by_token_hash_with_all_its_data() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_saved_code_is_found_by_token_hash_with_all_its_data(
            &accounts.password_resets(),
            &accounts.organizations(),
        ),
    );
}

#[test]
fn using_a_code_is_stored_and_final() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::using_a_code_is_stored_and_final(
        &accounts.password_resets(),
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn the_events_are_stored_with_the_code() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_events_are_stored_with_the_code(
        &accounts.password_resets(),
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn two_codes_never_share_a_token_hash() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::two_codes_never_share_a_token_hash(
        &accounts.password_resets(),
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_code_issued_by_someone_who_changed_is_not_stored() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_code_issued_by_someone_who_changed_is_not_stored(
            &accounts.password_resets(),
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_code_is_issued_only_once() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_code_is_issued_only_once(
        &accounts.password_resets(),
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_code_issued_by_a_deactivated_account_is_not_stored() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_code_issued_by_a_deactivated_account_is_not_stored(
            &accounts.password_resets(),
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn codes_that_ended_long_ago_are_forgotten() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::codes_that_ended_long_ago_are_forgotten(
        &accounts.password_resets(),
        &accounts.organizations(),
    ));
}
