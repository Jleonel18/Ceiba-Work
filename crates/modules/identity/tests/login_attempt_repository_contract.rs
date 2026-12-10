//! The in-memory login attempt repository honours the contract of its port.
//! The SQL adapters run the same cases in their own crate.

use ceiba_identity::testing::InMemoryLoginAttemptRepository;
use ceiba_identity::testing::login_attempt_repository_contract as contract;
use futures::executor::block_on;

#[test]
fn attempts_are_counted_and_stored() {
    block_on(contract::attempts_are_counted_and_stored(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn usernames_are_counted_apart() {
    block_on(contract::usernames_are_counted_apart(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn reaching_the_threshold_locks_the_next_attempts() {
    block_on(contract::reaching_the_threshold_locks_the_next_attempts(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn each_attempt_more_doubles_the_wait_up_to_the_maximum() {
    block_on(
        contract::each_attempt_more_doubles_the_wait_up_to_the_maximum(
            &InMemoryLoginAttemptRepository::default(),
        ),
    );
}

#[test]
fn attempts_while_locked_change_nothing() {
    block_on(contract::attempts_while_locked_change_nothing(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn attempts_are_forgotten_after_a_while() {
    block_on(contract::attempts_are_forgotten_after_a_while(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn clearing_forgets_the_record() {
    block_on(contract::clearing_forgets_the_record(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn forgetting_idle_records_deletes_only_those() {
    block_on(contract::forgetting_idle_records_deletes_only_those(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn a_locked_record_is_never_forgotten() {
    block_on(contract::a_locked_record_is_never_forgotten(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn attempts_at_the_same_time_are_counted_one_by_one() {
    block_on(contract::attempts_at_the_same_time_are_counted_one_by_one(
        &InMemoryLoginAttemptRepository::default(),
    ));
}

#[test]
fn forgetting_never_deletes_a_record_renewed_at_the_same_time() {
    block_on(
        contract::forgetting_never_deletes_a_record_renewed_at_the_same_time(
            &InMemoryLoginAttemptRepository::default(),
        ),
    );
}
