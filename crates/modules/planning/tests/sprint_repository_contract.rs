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

#[test]
fn a_start_saves_the_active_sprint_with_its_event() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::a_start_saves_the_active_sprint_with_its_event(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn an_old_start_revision_saves_nothing() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::an_old_start_revision_saves_nothing(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn another_active_sprint_prevents_a_start() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::another_active_sprint_prevents_a_start(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_parallel_sprint_starts_beside_an_active_one() {
    block_on(contract::a_parallel_sprint_starts_beside_an_active_one(
        &InMemorySprintRepository::new(),
    ));
}

#[test]
fn an_old_start_revision_is_reported_before_another_active_sprint() {
    let repository = InMemorySprintRepository::new();
    block_on(
        contract::an_old_start_revision_is_reported_before_another_active_sprint(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn an_active_sprint_in_another_project_does_not_prevent_a_start() {
    block_on(
        contract::an_active_sprint_in_another_project_does_not_prevent_a_start(
            &InMemorySprintRepository::new(),
        ),
    );
}

#[test]
fn a_close_saves_the_closed_sprint_with_its_event() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::a_close_saves_the_closed_sprint_with_its_event(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn an_old_close_revision_saves_nothing() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::an_old_close_revision_saves_nothing(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_closed_sprint_lets_another_one_start() {
    block_on(contract::a_closed_sprint_lets_another_one_start(
        &InMemorySprintRepository::new(),
    ));
}

#[test]
fn a_close_needs_a_planned_destination() {
    let repository = InMemorySprintRepository::new();
    block_on(contract::a_close_needs_a_planned_destination(
        &repository,
        stored_event_ids(&repository),
    ));
}
