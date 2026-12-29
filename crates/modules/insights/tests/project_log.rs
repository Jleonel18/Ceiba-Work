//! The in-memory log honours the contract of its port.

use ceiba_insights::testing::{InMemoryProjectLog, project_log_contract as contract};
use futures::executor::block_on;

#[test]
fn everything_comes_back_newest_first() {
    block_on(contract::everything_comes_back_newest_first(
        &InMemoryProjectLog::new(),
    ));
}

#[test]
fn entries_of_one_instant_go_by_identifier() {
    block_on(contract::entries_of_one_instant_go_by_identifier(
        &InMemoryProjectLog::new(),
    ));
}

#[test]
fn a_page_starts_after_its_cursor() {
    block_on(contract::a_page_starts_after_its_cursor(
        &InMemoryProjectLog::new(),
    ));
}

#[test]
fn each_project_has_its_own() {
    block_on(contract::each_project_has_its_own(
        &InMemoryProjectLog::new(),
    ));
}

#[test]
fn a_deleted_issue_leaves_only_its_deletion() {
    block_on(contract::a_deleted_issue_leaves_only_its_deletion(
        &InMemoryProjectLog::new(),
    ));
}

#[test]
fn every_change_reads_back_in_order() {
    block_on(contract::every_change_reads_back_in_order(
        &InMemoryProjectLog::new(),
    ));
}

#[test]
fn each_project_counts_its_own_changes() {
    block_on(contract::each_project_counts_its_own_changes(
        &InMemoryProjectLog::new(),
    ));
}
