//! The in-memory workflow repository honours the contract of its port. The
//! SQL adapters run the same cases in their own crate.

use ceiba_kernel::Id;
use ceiba_workflow::testing::InMemoryWorkflowRepository;
use ceiba_workflow::testing::workflow_repository_contract as contract;
use futures::executor::block_on;

fn stored_event_ids(repository: &InMemoryWorkflowRepository) -> impl AsyncFn() -> Vec<Id> {
    async || repository.stored_event_ids()
}

#[test]
fn an_unknown_project_has_no_workflow() {
    block_on(contract::an_unknown_project_has_no_workflow(
        &InMemoryWorkflowRepository::new(),
    ));
}

#[test]
fn a_new_workflow_is_found_as_it_was_saved() {
    let repository = InMemoryWorkflowRepository::new();
    block_on(contract::a_new_workflow_is_found_as_it_was_saved(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_project_gets_only_one_workflow() {
    let repository = InMemoryWorkflowRepository::new();
    block_on(contract::a_project_gets_only_one_workflow(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_change_is_saved_with_its_event() {
    let repository = InMemoryWorkflowRepository::new();
    block_on(contract::a_change_is_saved_with_its_event(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn the_order_and_the_default_done_status_are_kept() {
    block_on(contract::the_order_and_the_default_done_status_are_kept(
        &InMemoryWorkflowRepository::new(),
    ));
}

#[test]
fn the_columns_of_the_board_are_kept() {
    let repository = InMemoryWorkflowRepository::new();
    block_on(contract::the_columns_of_the_board_are_kept(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn the_mode_of_the_board_is_kept() {
    let repository = InMemoryWorkflowRepository::new();
    block_on(contract::the_mode_of_the_board_is_kept(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_save_from_a_stale_copy_stores_nothing() {
    let repository = InMemoryWorkflowRepository::new();
    block_on(contract::a_save_from_a_stale_copy_stores_nothing(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn of_two_saves_at_the_same_time_only_one_is_stored() {
    let repository = InMemoryWorkflowRepository::new();
    block_on(contract::of_two_saves_at_the_same_time_only_one_is_stored(
        &repository,
        stored_event_ids(&repository),
    ));
}
