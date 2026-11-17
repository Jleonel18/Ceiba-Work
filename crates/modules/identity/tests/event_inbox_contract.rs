//! The in-memory event inbox honours the contract of its port. The SQL
//! adapters run the same cases in their own crate.

use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_identity::testing::event_inbox_contract as contract;
use futures::executor::block_on;

#[test]
fn an_empty_storage_has_nothing_pending() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_empty_storage_has_nothing_pending(
        &accounts.event_inbox(),
    ));
}

#[test]
fn only_the_requested_kinds_are_pending() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::only_the_requested_kinds_are_pending(
        &accounts.organizations(),
        &accounts.event_inbox(),
    ));
}

#[test]
fn events_stored_before_any_delivery_are_pending() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::events_stored_before_any_delivery_are_pending(
        &accounts.organizations(),
        &accounts.event_inbox(),
    ));
}

#[test]
fn the_oldest_events_come_first() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_oldest_events_come_first(
        &accounts.organizations(),
        &accounts.event_inbox(),
    ));
}

#[test]
fn the_limit_is_respected() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_limit_is_respected(
        &accounts.organizations(),
        &accounts.event_inbox(),
    ));
}

#[test]
fn an_acknowledged_event_is_no_longer_pending_for_that_subscriber() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_acknowledged_event_is_no_longer_pending_for_that_subscriber(
            &accounts.organizations(),
            &accounts.event_inbox(),
        ),
    );
}

#[test]
fn an_acknowledged_event_is_still_pending_for_another_subscriber() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_acknowledged_event_is_still_pending_for_another_subscriber(
            &accounts.organizations(),
            &accounts.event_inbox(),
        ),
    );
}

#[test]
fn acknowledging_twice_is_fine() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::acknowledging_twice_is_fine(
        &accounts.organizations(),
        &accounts.event_inbox(),
    ));
}

#[test]
fn the_decoded_event_equals_the_stored_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_decoded_event_equals_the_stored_one(
        &accounts.organizations(),
        &accounts.event_inbox(),
    ));
}

#[test]
fn acknowledging_at_the_same_time_is_fine() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::acknowledging_at_the_same_time_is_fine(
        &accounts.organizations(),
        &accounts.event_inbox(),
    ));
}
