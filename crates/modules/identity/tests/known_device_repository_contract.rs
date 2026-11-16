//! The in-memory known device repository honours the contract of its port.
//! The SQL adapters run the same cases in their own crate.

use ceiba_identity::testing::known_device_repository_contract as contract;
use ceiba_identity::testing::{InMemoryAccountRepository, InMemoryKnownDeviceRepository};
use ceiba_kernel::Id;
use futures::executor::block_on;

fn stored_event_ids(devices: &InMemoryKnownDeviceRepository) -> impl AsyncFn() -> Vec<Id> {
    async || devices.stored_events().iter().map(|e| e.id()).collect()
}

#[test]
fn a_saved_device_is_found_by_its_token_hash() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_saved_device_is_found_by_its_token_hash(
        &InMemoryKnownDeviceRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn devices_are_listed_by_account() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::devices_are_listed_by_account(
        &InMemoryKnownDeviceRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn attempts_are_counted_on_each_device_apart() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::attempts_are_counted_on_each_device_apart(
        &InMemoryKnownDeviceRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn an_attempt_on_a_device_that_is_not_stored_counts_nothing() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_attempt_on_a_device_that_is_not_stored_counts_nothing(
            &InMemoryKnownDeviceRepository::default(),
            &accounts.organizations(),
        ),
    );
}

#[test]
fn attempts_at_the_same_time_are_counted_one_by_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::attempts_at_the_same_time_are_counted_one_by_one(
        &InMemoryKnownDeviceRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn marking_a_device_used_starts_its_count_again() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::marking_a_device_used_starts_its_count_again(
        &InMemoryKnownDeviceRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn new_devices_at_the_same_time_never_exceed_the_maximum() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::new_devices_at_the_same_time_never_exceed_the_maximum(
            &InMemoryKnownDeviceRepository::default(),
            &accounts.organizations(),
        ),
    );
}

#[test]
fn forgetting_every_device_of_an_account() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::forgetting_every_device_of_an_account(
        &InMemoryKnownDeviceRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn forgetting_unused_devices_deletes_only_those() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::forgetting_unused_devices_deletes_only_those(
        &InMemoryKnownDeviceRepository::default(),
        &accounts.organizations(),
    ));
}

#[test]
fn two_devices_never_share_a_token_hash() {
    let devices = InMemoryKnownDeviceRepository::default();
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::two_devices_never_share_a_token_hash(
        &devices,
        &accounts.organizations(),
        stored_event_ids(&devices),
    ));
}

#[test]
fn the_events_are_stored_with_the_device() {
    let devices = InMemoryKnownDeviceRepository::default();
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_events_are_stored_with_the_device(
        &devices,
        &accounts.organizations(),
        stored_event_ids(&devices),
    ));
}

#[test]
fn the_least_recently_used_devices_are_forgotten_beyond_the_maximum() {
    let devices = InMemoryKnownDeviceRepository::default();
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::the_least_recently_used_devices_are_forgotten_beyond_the_maximum(
            &devices,
            &accounts.organizations(),
            stored_event_ids(&devices),
        ),
    );
}

#[test]
fn forgetting_the_devices_of_an_account_keeps_the_exception() {
    let devices = InMemoryKnownDeviceRepository::default();
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::forgetting_the_devices_of_an_account_keeps_the_exception(
            &devices,
            &accounts.organizations(),
            stored_event_ids(&devices),
        ),
    );
}
