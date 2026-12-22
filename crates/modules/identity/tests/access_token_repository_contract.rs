//! The in-memory personal token repository honours the contract of its port.
//! The SQL adapters run the same cases in their own crate.

use ceiba_identity::testing::access_token_repository_contract as contract;
use ceiba_identity::testing::{InMemoryAccessTokenRepository, InMemoryAccountRepository};
use ceiba_kernel::Id;
use futures::executor::block_on;

fn stored_event_ids(tokens: &InMemoryAccessTokenRepository) -> impl AsyncFn() -> Vec<Id> {
    async || tokens.stored_events().iter().map(|e| e.id()).collect()
}

#[test]
fn a_token_is_found_by_its_hash_and_by_its_id() {
    let accounts = InMemoryAccountRepository::default();
    let tokens = InMemoryAccessTokenRepository::default();
    block_on(contract::a_token_is_found_by_its_hash_and_by_its_id(
        &tokens,
        &accounts.organizations(),
    ));
}

#[test]
fn only_the_tokens_of_the_person_there_are_listed() {
    let accounts = InMemoryAccountRepository::default();
    let tokens = InMemoryAccessTokenRepository::default();
    block_on(contract::only_the_tokens_of_the_person_there_are_listed(
        &tokens,
        &accounts.organizations(),
    ));
}

#[test]
fn a_token_is_stored_with_its_event_or_not_at_all() {
    let accounts = InMemoryAccountRepository::default();
    let tokens = InMemoryAccessTokenRepository::default();
    block_on(contract::a_token_is_stored_with_its_event_or_not_at_all(
        &tokens,
        &accounts.organizations(),
        stored_event_ids(&tokens),
    ));
}

#[test]
fn a_token_is_revoked_once() {
    let accounts = InMemoryAccountRepository::default();
    let tokens = InMemoryAccessTokenRepository::default();
    block_on(contract::a_token_is_revoked_once(
        &tokens,
        &accounts.organizations(),
        stored_event_ids(&tokens),
    ));
}

#[test]
fn only_tokens_ended_long_ago_are_forgotten() {
    let accounts = InMemoryAccountRepository::default();
    let tokens = InMemoryAccessTokenRepository::default();
    block_on(contract::only_tokens_ended_long_ago_are_forgotten(
        &tokens,
        &accounts.organizations(),
    ));
}
