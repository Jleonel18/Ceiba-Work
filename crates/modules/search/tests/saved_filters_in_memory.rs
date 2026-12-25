//! The contract of the saved filters, on the in-memory adapter (E8-2).

#![allow(clippy::unwrap_used)]

use ceiba_search::testing::{
    InMemorySavedFilterRepository, saved_filter_repository_contract as contract,
};

fn run(case: impl AsyncFn(&InMemorySavedFilterRepository)) {
    futures::executor::block_on(case(&InMemorySavedFilterRepository::new()));
}

#[test]
fn a_new_filter_is_found_as_it_was_saved() {
    run(async |repository| contract::a_new_filter_is_found_as_it_was_saved(repository).await);
}

#[test]
fn own_and_shared_filters_are_listed() {
    run(async |repository| contract::own_and_shared_filters_are_listed(repository).await);
}

#[test]
fn a_change_is_saved_from_its_revision() {
    run(async |repository| contract::a_change_is_saved_from_its_revision(repository).await);
}

#[test]
fn a_filter_is_deleted_from_its_revision() {
    run(async |repository| contract::a_filter_is_deleted_from_its_revision(repository).await);
}

#[test]
fn each_owner_keeps_a_limited_number_in_a_project() {
    run(async |repository| {
        contract::each_owner_keeps_a_limited_number_in_a_project(repository).await;
    });
}

#[test]
fn two_saves_at_once_do_not_pass_the_limit() {
    run(async |repository| contract::two_saves_at_once_do_not_pass_the_limit(repository).await);
}

#[test]
fn events_are_stored_with_their_change() {
    run(async |repository| {
        let events = repository.clone();
        contract::events_are_stored_with_their_change(repository, async move || {
            events
                .stored_events()
                .iter()
                .map(ceiba_search::domain::FilterEvent::id)
                .collect()
        })
        .await;
    });
}
