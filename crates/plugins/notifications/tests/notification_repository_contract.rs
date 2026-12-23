//! The in-memory adapter meets the contract of the storage port.

use ceiba_kernel::{Id, Timestamp};
use ceiba_notifications::domain::{AccountId, OrganizationId};
use ceiba_notifications::testing::{
    InMemoryNotificationRepository, notification_repository_contract as contract,
};
use futures::executor::block_on;

#[test]
fn notifications_are_kept_once_read_and_forgotten() {
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    block_on(contract::notifications_are_kept_once_read_and_forgotten(
        &InMemoryNotificationRepository::new(),
        AccountId::new(id()),
        OrganizationId::new(id()),
        [id(), id(), id()],
    ));
}

#[test]
fn what_is_not_read_in_time_is_taken_once() {
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    block_on(contract::what_is_not_read_in_time_is_taken_once(
        &InMemoryNotificationRepository::new(),
        [AccountId::new(id()), AccountId::new(id())],
        OrganizationId::new(id()),
        [id(), id(), id()],
    ));
}
