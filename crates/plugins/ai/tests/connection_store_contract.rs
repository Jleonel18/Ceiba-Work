//! The in-memory adapter meets the contract of the storage port.

use ceiba_ai::domain::{AccountId, AiConnected, AiDisconnected, OrganizationId};
use ceiba_ai::testing::{InMemoryConnectionStore, connection_store_contract as contract};
use ceiba_kernel::{Id, Timestamp};
use futures::executor::block_on;

#[test]
fn an_organization_has_one_connection_at_most() {
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    let store = InMemoryConnectionStore::default();
    block_on(contract::an_organization_has_one_connection_at_most(
        &store,
        AccountId::new(id()),
        OrganizationId::new(id()),
        OrganizationId::new(id()),
    ));
    let (on, off) = (AiConnected::NAME, AiDisconnected::NAME);
    assert_eq!(store.events(), [on, on, on, on, on, on, on, off]);
}
