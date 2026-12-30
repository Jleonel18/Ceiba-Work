//! The in-memory project repository honours the contract of its port. The
//! SQL adapters run the same cases in their own crate.

use ceiba_kernel::{Id, Timestamp};
use ceiba_projects::domain::{AccountId, OrganizationId};
use ceiba_projects::testing::InMemoryProjectRepository;
use ceiba_projects::testing::project_repository_contract as contract;
use futures::executor::block_on;

/// In memory nothing refers to organizations or accounts: new identifiers
/// are enough.
async fn organization_with_member() -> (OrganizationId, AccountId) {
    let now = Timestamp::UNIX_EPOCH;
    (
        OrganizationId::new(Id::new_v7(now)),
        AccountId::new(Id::new_v7(now)),
    )
}

async fn member_of(_organization: OrganizationId) -> AccountId {
    AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH))
}

fn stored_event_ids(repository: &InMemoryProjectRepository) -> impl AsyncFn() -> Vec<Id> {
    async || repository.stored_event_ids()
}

#[test]
fn an_empty_repository_has_no_projects() {
    block_on(contract::an_empty_repository_has_no_projects(
        &InMemoryProjectRepository::default(),
    ));
}

#[test]
fn a_new_project_is_read_back_with_its_admin() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_new_project_is_read_back_with_its_admin(
        &repository,
        organization_with_member,
    ));
}

#[test]
fn another_organization_may_have_the_same_key() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::another_organization_may_have_the_same_key(
        &repository,
        organization_with_member,
    ));
}

#[test]
fn a_new_project_is_stored_with_its_events() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_new_project_is_stored_with_its_events(
        &repository,
        organization_with_member,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_key_taken_in_the_organization_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_key_taken_in_the_organization_stores_nothing(
        &repository,
        organization_with_member,
        stored_event_ids(&repository),
    ));
}

#[test]
fn of_two_projects_saved_at_once_with_one_key_only_one_is_saved() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::of_two_projects_saved_at_once_with_one_key_only_one_is_saved(
            &repository,
            organization_with_member,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_membership_of_another_project_is_an_error() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_membership_of_another_project_is_an_error(
        &repository,
        organization_with_member,
        stored_event_ids(&repository),
    ));
}

#[test]
fn the_projects_of_a_member_are_found_with_its_membership() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::the_projects_of_a_member_are_found_with_its_membership(
            &repository,
            organization_with_member,
        ),
    );
}

#[test]
fn the_projects_of_an_organization_are_found_with_their_members() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::the_projects_of_an_organization_are_found_with_their_members(
            &repository,
            organization_with_member,
            member_of,
        ),
    );
}

#[test]
fn a_change_of_the_members_is_read_back() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_change_of_the_members_is_read_back(
        &repository,
        organization_with_member,
        member_of,
    ));
}

#[test]
fn a_change_of_the_members_is_stored_with_its_events() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_change_of_the_members_is_stored_with_its_events(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_change_of_the_members_read_before_another_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_change_of_the_members_read_before_another_stores_nothing(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn of_two_changes_of_the_members_at_once_only_one_is_saved() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::of_two_changes_of_the_members_at_once_only_one_is_saved(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_change_of_a_membership_of_another_project_is_an_error() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_change_of_a_membership_of_another_project_is_an_error(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn someone_whose_membership_would_not_count_is_not_added() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::someone_whose_membership_would_not_count_is_not_added(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_membership_is_revoked_only_while_it_does_not_count() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_membership_is_revoked_only_while_it_does_not_count(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_standing_is_kept_only_when_newer() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_standing_is_kept_only_when_newer(
        &repository,
        organization_with_member,
    ));
}

#[test]
fn a_creator_whose_membership_would_not_count_creates_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_creator_whose_membership_would_not_count_creates_nothing(
            &repository,
            organization_with_member,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_change_by_an_actor_whose_membership_no_longer_counts_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_change_by_an_actor_whose_membership_no_longer_counts_stores_nothing(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn taking_away_the_last_admin_that_counts_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::taking_away_the_last_admin_that_counts_stores_nothing(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_role_change_is_read_back() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_role_change_is_read_back(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn demoting_the_last_admin_that_counts_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::demoting_the_last_admin_that_counts_stores_nothing(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_role_change_of_a_membership_that_no_longer_counts_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_role_change_of_a_membership_that_no_longer_counts_stores_nothing(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_project_whose_creator_is_no_admin_is_an_error() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_project_whose_creator_is_no_admin_is_an_error(
        &repository,
        organization_with_member,
        stored_event_ids(&repository),
    ));
}

#[test]
fn the_owner_whose_membership_no_longer_counts_takes_over_with_a_new_one() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::the_owner_whose_membership_no_longer_counts_takes_over_with_a_new_one(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_project_is_found_by_its_code() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_project_is_found_by_its_code(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_code_taken_in_the_server_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_code_taken_in_the_server_stores_nothing(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_new_code_is_read_back_with_its_event() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_new_code_is_read_back_with_its_event(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn of_two_new_codes_at_once_only_one_is_saved() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::of_two_new_codes_at_once_only_one_is_saved(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_new_code_another_project_has_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_new_code_another_project_has_stores_nothing(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_new_code_by_an_actor_whose_membership_no_longer_counts_stores_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_new_code_by_an_actor_whose_membership_no_longer_counts_stores_nothing(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_removal_by_an_admin_is_remembered_until_added_again() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_removal_by_an_admin_is_remembered_until_added_again(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_taken_key_is_reported_before_a_taken_code() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_taken_key_is_reported_before_a_taken_code(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn new_details_are_read_back_and_the_old_key_stays() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::new_details_are_read_back_and_the_old_key_stays(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn stale_details_are_not_saved() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::stale_details_are_not_saved(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn of_two_projects_that_want_one_key_at_once_only_one_gets_it() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::of_two_projects_that_want_one_key_at_once_only_one_gets_it(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}

#[test]
fn a_deleted_project_is_gone_and_its_keys_are_free() {
    let repository = InMemoryProjectRepository::default();
    block_on(contract::a_deleted_project_is_gone_and_its_keys_are_free(
        &repository,
        organization_with_member,
        member_of,
        stored_event_ids(&repository),
    ));
}

#[test]
fn a_deletion_by_an_actor_whose_membership_no_longer_counts_changes_nothing() {
    let repository = InMemoryProjectRepository::default();
    block_on(
        contract::a_deletion_by_an_actor_whose_membership_no_longer_counts_changes_nothing(
            &repository,
            organization_with_member,
            member_of,
            stored_event_ids(&repository),
        ),
    );
}
