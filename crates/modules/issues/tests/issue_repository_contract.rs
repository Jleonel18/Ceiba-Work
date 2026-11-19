//! The in-memory issue repository honours the contract of its port. The
//! SQL adapters will run the same cases in their own crate.

use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_issues::testing::issue_repository_contract as contract;
use ceiba_kernel::Id;
use futures::executor::block_on;

fn stored_event_ids(repository: &InMemoryIssueRepository) -> impl AsyncFn() -> Vec<Id> {
    async || repository.stored_event_ids()
}

#[test]
fn an_unknown_issue_is_not_found() {
    block_on(contract::an_unknown_issue_is_not_found(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_new_issue_is_found_as_it_was_created() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_new_issue_is_found_as_it_was_created(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn the_parent_is_kept() {
    block_on(contract::the_parent_is_kept(&InMemoryIssueRepository::new()));
}

#[test]
fn each_project_numbers_its_issues_from_one() {
    block_on(contract::each_project_numbers_its_issues_from_one(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_failed_creation_spends_no_number() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_failed_creation_spends_no_number(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn two_creations_at_the_same_time_get_consecutive_numbers() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::two_creations_at_the_same_time_get_consecutive_numbers(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}
