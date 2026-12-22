//! The in-memory adapter meets the contract of the storage port.

use ceiba_email::domain::{AccountId, OrganizationId};
use ceiba_email::testing::{
    InMemoryPreferenceRepository, preference_repository_contract as contract,
};
use ceiba_kernel::{Id, Timestamp};
use futures::executor::block_on;

#[test]
fn preferences_are_kept_for_each_person() {
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    block_on(contract::preferences_are_kept_for_each_person(
        &InMemoryPreferenceRepository::default(),
        [AccountId::new(id()), AccountId::new(id())],
        OrganizationId::new(id()),
    ));
}
