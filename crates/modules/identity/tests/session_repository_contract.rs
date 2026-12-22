//! The in-memory session repository honours the contract of its port. The
//! SQL adapters run the same cases in their own crate.

use ceiba_identity::testing::session_repository_contract as contract;
use ceiba_identity::testing::{InMemoryAccountRepository, InMemorySessionRepository};
use ceiba_kernel::Id;
use futures::executor::block_on;

fn stored_event_ids(sessions: &InMemorySessionRepository) -> impl AsyncFn() -> Vec<Id> {
    async || sessions.stored_events().iter().map(|e| e.id()).collect()
}

#[test]
fn a_saved_session_is_found_by_token_hash_and_by_id() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_saved_session_is_found_by_token_hash_and_by_id(
        &InMemorySessionRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn an_unknown_session_is_not_found() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_unknown_session_is_not_found(
        &InMemorySessionRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn sessions_are_listed_by_account() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::sessions_are_listed_by_account(
        &InMemorySessionRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn saving_a_session_again_updates_it() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::saving_a_session_again_updates_it(
        &InMemorySessionRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn an_older_copy_never_lowers_the_credential_version() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_older_copy_never_lowers_the_credential_version(
        &InMemorySessionRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn two_sessions_never_share_a_token_hash() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::two_sessions_never_share_a_token_hash(
        &InMemorySessionRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn the_events_are_stored_with_the_session() {
    let sessions = InMemorySessionRepository::default();
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_events_are_stored_with_the_session(
        &sessions,
        &accounts.organizations(),
        stored_event_ids(&sessions),
    ));
}

#[test]
fn an_event_that_cannot_be_stored_leaves_the_session_as_it_was() {
    let sessions = InMemorySessionRepository::default();
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_event_that_cannot_be_stored_leaves_the_session_as_it_was(
            &sessions,
            &accounts.organizations(),
            stored_event_ids(&sessions),
        ),
    );
}

#[test]
fn a_revoked_session_is_never_overwritten_by_an_older_copy() {
    let sessions = InMemorySessionRepository::default();
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_revoked_session_is_never_overwritten_by_an_older_copy(
            &sessions,
            &accounts.organizations(),
            stored_event_ids(&sessions),
        ),
    );
}

#[test]
fn sessions_that_ended_long_ago_are_forgotten() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::sessions_that_ended_long_ago_are_forgotten(
        &InMemorySessionRepository::default(),
        &accounts.organizations(),
    ));
}
