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

#[test]
fn a_project_lists_its_issues_by_number() {
    block_on(contract::a_project_lists_its_issues_by_number(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_status_with_issues_is_kept_in_the_workflow() {
    block_on(contract::a_status_with_issues_is_kept_in_the_workflow(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_retired_status_refuses_every_creation() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_retired_status_refuses_every_creation(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn the_latest_mark_decides() {
    block_on(contract::the_latest_mark_decides(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_retirement_and_a_creation_at_the_same_time_never_both_win() {
    block_on(
        contract::a_retirement_and_a_creation_at_the_same_time_never_both_win(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn an_edited_issue_keeps_every_field() {
    block_on(contract::an_edited_issue_keeps_every_field(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn an_edit_from_another_revision_is_stale() {
    block_on(contract::an_edit_from_another_revision_is_stale(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn an_edit_stores_its_events_with_the_issue() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::an_edit_stores_its_events_with_the_issue(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_creation_by_someone_who_may_not_write_is_refused() {
    block_on(
        contract::a_creation_by_someone_who_may_not_write_is_refused(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn the_copy_of_the_writers_is_per_project() {
    block_on(contract::the_copy_of_the_writers_is_per_project(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn an_edit_by_or_for_someone_who_may_not_write_is_refused() {
    block_on(
        contract::an_edit_by_or_for_someone_who_may_not_write_is_refused(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn two_refreshes_of_a_project_never_overlap() {
    block_on(contract::two_refreshes_of_a_project_never_overlap(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_move_is_stored_with_its_event() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_move_is_stored_with_its_event(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_move_from_a_status_the_issue_left_is_stale() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_move_from_a_status_the_issue_left_is_stale(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_move_to_a_retired_status_is_refused() {
    block_on(contract::a_move_to_a_retired_status_is_refused(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_move_and_a_retirement_at_the_same_time_never_both_win() {
    block_on(
        contract::a_move_and_a_retirement_at_the_same_time_never_both_win(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn a_move_by_someone_who_may_not_write_is_refused() {
    block_on(contract::a_move_by_someone_who_may_not_write_is_refused(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_move_next_to_a_neighbour_seen_in_another_status() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_move_next_to_a_neighbour_seen_in_another_status(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_move_after_a_neighbour_sets_an_intermediate_rank() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_move_after_a_neighbour_sets_an_intermediate_rank(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_move_before_a_neighbour_sets_an_intermediate_rank() {
    block_on(
        contract::a_move_before_a_neighbour_sets_an_intermediate_rank(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn reordering_alone_does_not_raise_revision() {
    block_on(contract::reordering_alone_does_not_raise_revision(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn an_invalid_neighbour_is_stale_without_changes_or_events() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::an_invalid_neighbour_is_stale_without_changes_or_events(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_new_issue_is_appended_after_deleted_issues() {
    block_on(contract::a_new_issue_is_appended_after_deleted_issues(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn many_new_issues_keep_getting_a_rank() {
    block_on(contract::many_new_issues_keep_getting_a_rank(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_move_after_a_neighbour_leaves_the_rank_of_a_deleted_issue() {
    block_on(
        contract::a_move_after_a_neighbour_leaves_the_rank_of_a_deleted_issue(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn a_reordering_inside_a_retired_status_is_not_refused() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_reordering_inside_a_retired_status_is_not_refused(&repository, |issue| {
            match repository.seed_issue(issue) {
                Ok(()) => (),
                Err(error) => panic!("failed to seed issue: {error:?}"),
            }
        }),
    );
}

#[test]
fn an_exhausted_rank_is_refused_without_changes() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::an_exhausted_rank_is_refused_without_changes(
        &repository,
        |issue| match repository.seed_issue(issue) {
            Ok(()) => (),
            Err(error) => panic!("failed to seed issue: {error:?}"),
        },
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_deleted_issue_is_no_longer_seen() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_deleted_issue_is_no_longer_seen(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_deleted_issue_is_neither_edited_nor_moved() {
    block_on(contract::a_deleted_issue_is_neither_edited_nor_moved(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn an_issue_with_children_is_not_deleted() {
    block_on(contract::an_issue_with_children_is_not_deleted(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn subtasks_are_deleted_with_their_issue() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::subtasks_are_deleted_with_their_issue(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn an_edit_under_a_deleted_parent_is_refused() {
    block_on(contract::an_edit_under_a_deleted_parent_is_refused(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_deletion_and_a_new_child_at_the_same_time_never_both_win() {
    block_on(
        contract::a_deletion_and_a_new_child_at_the_same_time_never_both_win(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn a_deletion_by_someone_who_may_not_write_is_refused() {
    block_on(
        contract::a_deletion_by_someone_who_may_not_write_is_refused(
            &InMemoryIssueRepository::new(),
        ),
    );
}

// Comments (E4-4, D49).

#[test]
fn a_comment_is_stored_and_listed_from_the_oldest() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_comment_is_stored_and_listed_from_the_oldest(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_comment_on_a_deleted_issue_is_refused() {
    block_on(contract::a_comment_on_a_deleted_issue_is_refused(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_comment_by_someone_who_may_not_write_is_refused() {
    block_on(contract::a_comment_by_someone_who_may_not_write_is_refused(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_comment_and_a_deletion_at_the_same_time_never_show_a_comment() {
    block_on(
        contract::a_comment_and_a_deletion_at_the_same_time_never_show_a_comment(
            &InMemoryIssueRepository::new(),
        ),
    );
}

// Watching and history (E4-7, D50).

#[test]
fn watchers_are_idempotent_and_ordered() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::watchers_are_idempotent_and_ordered(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn concurrent_watch_requests_are_idempotent() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::concurrent_watch_requests_are_idempotent(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn unwatch_is_idempotent_and_stores_its_event() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::unwatch_is_idempotent_and_stores_its_event(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn watching_or_unwatching_a_deleted_issue_is_refused() {
    block_on(contract::watching_or_unwatching_a_deleted_issue_is_refused(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_watch_and_deletion_at_the_same_time_never_show_a_watcher() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_watch_and_deletion_at_the_same_time_never_show_a_watcher(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn history_is_filtered_and_ordered() {
    block_on(contract::history_is_filtered_and_ordered(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn watch_changes_of_a_pair_never_share_an_instant() {
    block_on(contract::watch_changes_of_a_pair_never_share_an_instant(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn closing_a_sprint_moves_its_unfinished_issues() {
    let repository = InMemoryIssueRepository::new();
    let events = repository.clone();
    block_on(contract::closing_a_sprint_moves_its_unfinished_issues(
        &repository,
        async || events.stored_event_ids(),
    ));
}

#[test]
fn no_issue_goes_to_a_released_sprint() {
    block_on(contract::no_issue_goes_to_a_released_sprint(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn edits_racing_a_release_leave_nothing_in_the_closed_sprint() {
    block_on(
        contract::edits_racing_a_release_leave_nothing_in_the_closed_sprint(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn releasing_a_version_moves_its_open_issues() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::releasing_a_version_moves_its_open_issues(
        &repository,
        async || repository.stored_event_ids(),
    ));
}

#[test]
fn no_issue_goes_to_a_released_version() {
    block_on(contract::no_issue_goes_to_a_released_version(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn edits_racing_a_release_leave_nothing_open_in_the_released_version() {
    block_on(
        contract::edits_racing_a_release_leave_nothing_open_in_the_released_version(
            &InMemoryIssueRepository::new(),
        ),
    );
}

#[test]
fn a_release_to_a_closed_sprint_goes_to_the_backlog() {
    block_on(contract::a_release_to_a_closed_sprint_goes_to_the_backlog(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_backlog_reordering_ignores_the_status_of_the_neighbour() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_backlog_reordering_ignores_the_status_of_the_neighbour(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_backlog_reordering_next_to_a_planned_issue_is_stale() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_backlog_reordering_next_to_a_planned_issue_is_stale(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_sprint_reordering_stays_inside_its_sprint() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_sprint_reordering_stays_inside_its_sprint(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_reordering_finds_the_neighbour_where_it_is_seen() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_reordering_finds_the_neighbour_where_it_is_seen(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_sprint_reordering_ignores_the_status_of_the_neighbour() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_sprint_reordering_ignores_the_status_of_the_neighbour(&repository));
}

#[test]
fn a_backlog_reordering_refuses_neighbours_out_of_the_view() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_backlog_reordering_refuses_neighbours_out_of_the_view(
            &repository,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_backlog_reordering_looks_at_the_sprint_stored() {
    let repository = InMemoryIssueRepository::new();
    block_on(contract::a_backlog_reordering_looks_at_the_sprint_stored(
        &repository,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_backlog_reordering_inside_a_retired_status_is_not_refused() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_backlog_reordering_inside_a_retired_status_is_not_refused(
            &repository,
            |issue| match repository.seed_issue(issue) {
                Ok(()) => (),
                Err(error) => panic!("failed to seed issue: {error:?}"),
            },
        ),
    );
}

#[test]
fn a_backlog_reordering_with_an_exhausted_rank_is_refused() {
    let repository = InMemoryIssueRepository::new();
    block_on(
        contract::a_backlog_reordering_with_an_exhausted_rank_is_refused(
            &repository,
            |issue| match repository.seed_issue(issue) {
                Ok(()) => (),
                Err(error) => panic!("failed to seed issue: {error:?}"),
            },
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn the_blockers_of_an_issue_are_stored_with_it() {
    block_on(contract::the_blockers_of_an_issue_are_stored_with_it(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn an_edit_blocked_by_a_deleted_issue_is_refused() {
    block_on(contract::an_edit_blocked_by_a_deleted_issue_is_refused(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn blockers_never_wait_in_circle() {
    block_on(contract::blockers_never_wait_in_circle(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_file_is_stored_read_and_removed() {
    block_on(contract::a_file_is_stored_read_and_removed(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn a_file_needs_a_writer_and_an_issue_that_is_seen() {
    block_on(contract::a_file_needs_a_writer_and_an_issue_that_is_seen(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn the_files_of_an_organization_never_weigh_too_much() {
    block_on(contract::the_files_of_an_organization_never_weigh_too_much(
        &InMemoryIssueRepository::new(),
    ));
}

#[test]
fn an_issue_never_has_too_many_files() {
    block_on(contract::an_issue_never_has_too_many_files(
        &InMemoryIssueRepository::new(),
    ));
}
