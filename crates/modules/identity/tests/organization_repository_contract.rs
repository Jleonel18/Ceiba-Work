//! The in-memory organization repository honours the contract of its port.
//! The SQL adapters run the same cases in their own crate.

#![allow(clippy::unwrap_used)]

use ceiba_identity::domain::{AccountId, Organization, OrganizationId, OrganizationName, TeamCode};
use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_identity::testing::organization_repository_contract as contract;
use ceiba_kernel::{Id, Timestamp};
use futures::executor::block_on;

fn stored_event_ids(accounts: &InMemoryAccountRepository) -> impl AsyncFn() -> Vec<Id> {
    async || accounts.stored_events().iter().map(|e| e.id()).collect()
}

#[test]
fn an_empty_repository_has_no_organization() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_empty_repository_has_no_organization(
        &accounts.organizations(),
    ));
}

#[test]
fn simultaneous_registrations_of_one_username_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::simultaneous_registrations_of_one_username_save_exactly_one(
            &accounts.organizations(),
        ),
    );
}

#[test]
fn memberships_are_found_by_account_and_by_organization() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::memberships_are_found_by_account_and_by_organization(&accounts.organizations()),
    );
}

#[test]
fn a_member_one_revision_ahead_is_saved_with_its_events() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_member_one_revision_ahead_is_saved_with_its_events(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_stale_copy_of_a_member_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_stale_copy_of_a_member_is_refused(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn simultaneous_saves_of_one_member_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::simultaneous_saves_of_one_member_save_exactly_one(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_organization_never_has_two_owners() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_organization_never_has_two_owners(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}
#[test]
fn an_organization_never_loses_its_owner() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_organization_never_loses_its_owner(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}
#[test]
fn an_expelled_member_is_stored_as_expelled() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_expelled_member_is_stored_as_expelled(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn simultaneous_foundings_with_one_username_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::simultaneous_foundings_with_one_username_save_exactly_one(
            &accounts.organizations(),
            &accounts,
        ),
    );
}

#[test]
fn founding_stores_the_account_the_organization_and_its_owner() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::founding_stores_the_account_the_organization_and_its_owner(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn founding_with_the_local_account_stores_it_without_email_or_password() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::founding_with_the_local_account_stores_it_without_email_or_password(
            &accounts.organizations(),
            &accounts,
        ),
    );
}

#[test]
fn founding_refuses_when_an_organization_exists() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::founding_refuses_when_an_organization_exists(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn simultaneous_foundings_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::simultaneous_foundings_save_exactly_one(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn founding_refuses_a_taken_username_or_email() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::founding_refuses_a_taken_username_or_email(
        &accounts.organizations(),
        &accounts,
        async |account: &ceiba_identity::domain::Account| accounts.insert_account_directly(account),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn registering_a_member_stores_the_account_and_its_membership() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::registering_a_member_stores_the_account_and_its_membership(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn register_member_refuses_a_taken_username_or_email() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::register_member_refuses_a_taken_username_or_email(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_event_that_cannot_be_stored_leaves_nothing() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_event_that_cannot_be_stored_leaves_nothing(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_membership_of_another_account_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_membership_of_another_account_is_refused(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_organization_one_revision_ahead_is_saved_with_its_events() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_organization_one_revision_ahead_is_saved_with_its_events(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_stale_copy_of_an_organization_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_stale_copy_of_an_organization_is_refused(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn simultaneous_saves_of_one_organization_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::simultaneous_saves_of_one_organization_save_exactly_one(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_renaming_never_undoes_another_change() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_renaming_never_undoes_another_change(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_organization_change_by_an_actor_that_changed_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_organization_change_by_an_actor_that_changed_is_refused(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_registration_with_a_replaced_team_code_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_registration_with_a_replaced_team_code_is_refused(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn an_organization_change_by_a_deactivated_actor_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_organization_change_by_a_deactivated_actor_is_refused(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_member_change_by_an_actor_that_changed_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_member_change_by_an_actor_that_changed_is_refused(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn an_actor_changing_its_own_membership_is_checked_before_the_change() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_actor_changing_its_own_membership_is_checked_before_the_change(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn admins_expelling_each_other_at_once_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::admins_expelling_each_other_at_once_save_exactly_one(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn simultaneous_saves_of_one_member_by_one_actor_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::simultaneous_saves_of_one_member_by_one_actor_save_exactly_one(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_member_change_by_a_deactivated_actor_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_member_change_by_a_deactivated_actor_is_refused(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn admins_removing_each_other_at_once_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::admins_removing_each_other_at_once_save_exactly_one(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn appointing_and_expelling_one_member_at_once_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::appointing_and_expelling_one_member_at_once_save_exactly_one(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn stepping_down_while_being_expelled_saves_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::stepping_down_while_being_expelled_saves_exactly_one(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn an_offer_of_ownership_is_stored_with_its_event() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::an_offer_of_ownership_is_stored_with_its_event(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_offer_of_ownership_only_replaces_the_one_it_names() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_offer_of_ownership_only_replaces_the_one_it_names(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn an_offer_of_ownership_with_a_member_that_changed_is_refused() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_offer_of_ownership_with_a_member_that_changed_is_refused(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_transfer_of_ownership_ends_once() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_transfer_of_ownership_ends_once(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_handover_of_ownership_changes_both_members() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_handover_of_ownership_changes_both_members(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn a_handover_of_ownership_that_cannot_be_saved_changes_nothing() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_handover_of_ownership_that_cannot_be_saved_changes_nothing(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn a_password_change_ends_an_offer_of_ownership() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_password_change_ends_an_offer_of_ownership(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn the_password_of_an_owner_is_not_reset() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::the_password_of_an_owner_is_not_reset(
        &accounts.organizations(),
        &accounts,
        stored_event_ids(&accounts),
    ));
}

#[test]
fn accepting_while_the_password_is_reset_saves_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::accepting_while_the_password_is_reset_saves_exactly_one(
            &accounts.organizations(),
            &accounts,
        ),
    );
}

#[test]
fn a_transfer_of_ownership_with_the_wrong_members_is_an_error() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_transfer_of_ownership_with_the_wrong_members_is_an_error(
            &accounts.organizations(),
        ),
    );
}

#[test]
fn simultaneous_offers_of_ownership_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::simultaneous_offers_of_ownership_save_exactly_one(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn accepting_and_cancelling_a_transfer_at_once_save_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::accepting_and_cancelling_a_transfer_at_once_save_exactly_one(
            &accounts.organizations(),
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn accepting_while_being_expelled_saves_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::accepting_while_being_expelled_saves_exactly_one(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn an_activation_is_saved_with_every_membership_or_not_at_all() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::an_activation_is_saved_with_every_membership_or_not_at_all(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
            join_another(&accounts),
        ),
    );
}

#[test]
fn accepting_while_the_account_is_deactivated_saves_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::accepting_while_the_account_is_deactivated_saves_exactly_one(
            &accounts.organizations(),
            &accounts,
        ),
    );
}

/// Another organization, with `account` in it, stored behind the ports.
fn join_another(accounts: &InMemoryAccountRepository) -> impl AsyncFn(AccountId) -> OrganizationId {
    async |account| {
        let now = Timestamp::UNIX_EPOCH;
        let id = OrganizationId::new(Id::new_v7(now));
        let (other, _, _) = Organization::found(
            id,
            Id::new_v7(now),
            OrganizationName::new("Otra").unwrap(),
            TeamCode::parse("BBBB-CCCC-DDDD").unwrap(),
            AccountId::new(Id::new_v7(now)),
            now,
        );
        let (member, _) = other
            .admit_with_code(other.team_code(), account, Id::new_v7(now), now)
            .unwrap();
        accounts.organizations().insert_directly(&other, &[member]);
        id
    }
}

#[test]
fn joining_another_organization_is_saved_whole_or_not_at_all() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::joining_another_organization_is_saved_whole_or_not_at_all(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
            join_another(&accounts),
        ),
    );
}

#[test]
fn joining_twice_at_once_saves_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::joining_twice_at_once_saves_exactly_one(
        &accounts.organizations(),
        join_another(&accounts),
    ));
}

#[test]
fn a_password_is_not_reset_after_joining_another_organization() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::a_password_is_not_reset_after_joining_another_organization(
            &accounts.organizations(),
            &accounts,
            join_another(&accounts),
        ),
    );
}

#[test]
fn who_left_comes_back_over_their_membership() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::who_left_comes_back_over_their_membership(
        &accounts.organizations(),
        stored_event_ids(&accounts),
    ));
}

#[test]
fn of_coming_back_and_another_change_exactly_one_is_saved() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::of_coming_back_and_another_change_exactly_one_is_saved(
            &accounts.organizations(),
            &accounts,
        ),
    );
}

#[test]
fn a_password_is_not_reset_after_leaving() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::a_password_is_not_reset_after_leaving(
        &accounts.organizations(),
        &accounts,
        join_another(&accounts),
    ));
}

#[test]
fn joining_while_the_account_changes_saves_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::joining_while_the_account_changes_saves_exactly_one(
            &accounts.organizations(),
            &accounts,
            join_another(&accounts),
        ),
    );
}

#[test]
fn founding_another_organization_is_saved_whole_or_not_at_all() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::founding_another_organization_is_saved_whole_or_not_at_all(
            &accounts.organizations(),
            &accounts,
            stored_event_ids(&accounts),
        ),
    );
}

#[test]
fn founding_never_passes_the_limit() {
    let accounts = InMemoryAccountRepository::default();
    block_on(contract::founding_never_passes_the_limit(
        &accounts.organizations(),
    ));
}

#[test]
fn founding_another_while_the_account_changes_saves_exactly_one() {
    let accounts = InMemoryAccountRepository::default();
    block_on(
        contract::founding_another_while_the_account_changes_saves_exactly_one(
            &accounts.organizations(),
            &accounts,
        ),
    );
}
