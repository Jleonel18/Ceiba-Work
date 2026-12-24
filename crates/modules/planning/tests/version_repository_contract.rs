//! Contract tests for the in-memory version repository (E7-1).

use ceiba_planning::domain::VersionEvent;
use ceiba_planning::testing::InMemoryVersionRepository;
use ceiba_planning::testing::version_repository_contract as contract;
use futures::executor::block_on;

#[test]
fn a_new_version_is_found() {
    block_on(contract::a_new_version_is_found(
        &InMemoryVersionRepository::new(),
    ));
}

#[test]
fn versions_are_listed_by_creation_time() {
    block_on(contract::versions_are_listed_by_creation_time(
        &InMemoryVersionRepository::new(),
    ));
}

#[test]
fn a_name_is_taken_once_per_project() {
    block_on(contract::a_name_is_taken_once_per_project(
        &InMemoryVersionRepository::new(),
    ));
}

#[test]
fn a_change_is_saved_from_its_revision() {
    block_on(contract::a_change_is_saved_from_its_revision(
        &InMemoryVersionRepository::new(),
    ));
}

#[test]
fn events_are_stored_with_their_change() {
    let repository = InMemoryVersionRepository::new();
    block_on(contract::events_are_stored_with_their_change(
        &repository,
        async || {
            repository
                .stored_events()
                .iter()
                .map(VersionEvent::id)
                .collect()
        },
    ));
}
