//! The in-memory repository of codes to reset a password honours the
//! contract of its port. The SQL adapters run the same cases in their crate.

use ceiba_identity::testing::password_reset_repository_contract as contract;
use ceiba_identity::testing::{InMemoryAccountRepository, InMemoryPasswordResetRepository};
use futures::executor::block_on;

#[test]
fn a_saved_code_is_found_by_token_hash_with_all_its_data() {
    block_on(
        contract::a_saved_code_is_found_by_token_hash_with_all_its_data(
            &InMemoryPasswordResetRepository::default(),
            &InMemoryAccountRepository::default().organizations(),
        ),
    );
}

#[test]
fn using_a_code_is_stored_and_final() {
    let resets = InMemoryPasswordResetRepository::default();
    block_on(contract::using_a_code_is_stored_and_final(
        &resets,
        &InMemoryAccountRepository::default().organizations(),
        async || resets.stored_events().iter().map(|e| e.id()).collect(),
    ));
}

#[test]
fn the_events_are_stored_with_the_code() {
    let resets = InMemoryPasswordResetRepository::default();
    block_on(contract::the_events_are_stored_with_the_code(
        &resets,
        &InMemoryAccountRepository::default().organizations(),
        async || resets.stored_events().iter().map(|e| e.id()).collect(),
    ));
}

#[test]
fn two_codes_never_share_a_token_hash() {
    let resets = InMemoryPasswordResetRepository::default();
    block_on(contract::two_codes_never_share_a_token_hash(
        &resets,
        &InMemoryAccountRepository::default().organizations(),
        async || resets.stored_events().iter().map(|e| e.id()).collect(),
    ));
}
