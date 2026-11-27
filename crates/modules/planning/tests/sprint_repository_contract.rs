//! Contract tests for the in-memory sprint repository.

use ceiba_kernel::Id;
use ceiba_planning::testing::InMemorySprintRepository;
use ceiba_planning::testing::sprint_repository_contract as contract;
use futures::executor::block_on;

fn stored_event_ids(repository: &InMemorySprintRepository) -> impl AsyncFn() -> Vec<Id> {
    async || repository.stored_event_ids()
}

#[test]
fn an_unknown_sprint_is_not_found() {
    block_on(contract::an_unknown_sprint_is_not_found(
        &InMemorySprintRepository::new(),
    ));
}

#[test]
fn a_new_sprint_is_found_with_its_event() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::a_new_sprint_is_found_with_its_event(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn project_sprints_are_listed_by_creation_time() {
    block_on(contract::project_sprints_are_listed_by_creation_time(
        &InMemorySprintRepository::new(),
    ));
}

#[test]
fn an_edit_saves_the_new_revision_with_its_event() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::an_edit_saves_the_new_revision_with_its_event(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn an_old_revision_saves_nothing() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::an_old_revision_saves_nothing(
        &repository,
        stored_event_ids(&repository),
    ));
}
