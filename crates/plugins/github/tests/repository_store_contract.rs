//! The in-memory adapter meets the contract of the storage port.

use ceiba_github::domain::{AccountId, OrganizationId};
use ceiba_github::testing::InMemoryRepositoryStore;
use ceiba_github::testing::repository_store_contract::{self as contract, Place};
use ceiba_kernel::{Id, Timestamp};
use futures::executor::block_on;

fn place() -> Place {
    Place {
        account: AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
        organization: OrganizationId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
    }
}

#[test]
fn repositories_are_connected_once_and_disconnected() {
    let store = InMemoryRepositoryStore::default();
    block_on(contract::repositories_are_connected_once_and_disconnected(
        &store,
        place(),
    ));
}

#[test]
fn links_are_stored_replaced_and_removed() {
    let store = InMemoryRepositoryStore::default();
    block_on(contract::links_are_stored_replaced_and_removed(
        &store,
        place(),
    ));
}

#[test]
fn a_repository_is_taken_once_when_it_is_due() {
    let store = InMemoryRepositoryStore::default();
    block_on(contract::a_repository_is_taken_once_when_it_is_due(
        &store,
        place(),
    ));
}
