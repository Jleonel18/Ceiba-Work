//! The in-memory adapter keeps the contract of its port.

#![allow(clippy::expect_used)]

use ceiba_kernel::{Clock as _, IdGenerator as _, SystemClock, UuidV7Generator};
use ceiba_plugins::domain::{InstalledPlugins, OrganizationId, Plugin, PluginsChosen, ProjectId};
use ceiba_plugins::testing::InMemoryPluginChoiceRepository;
use ceiba_plugins::testing::plugin_choice_repository_contract::{
    choices_are_saved_one_after_the_other, each_project_turns_its_own_off,
    only_the_data_of_a_plugin_not_in_use_is_erased,
};

#[test]
fn choices_are_saved_one_after_the_other_in_memory() {
    let choices = InMemoryPluginChoiceRepository::new();
    let ids = UuidV7Generator::new(SystemClock);
    let expected = futures::executor::block_on(choices_are_saved_one_after_the_other(
        &choices,
        OrganizationId::new(ids.generate()),
        || ids.generate(),
        SystemClock.now(),
    ));
    let stored: Vec<_> = choices
        .stored_events()
        .iter()
        .map(|event: &PluginsChosen| event.event_id)
        .collect();
    assert_eq!(stored, expected);
}

#[test]
fn only_the_data_of_a_plugin_not_in_use_is_erased_in_memory() {
    let choices = InMemoryPluginChoiceRepository::new();
    let without = InstalledPlugins::only([Plugin::Ai]).expect("a valid installation");
    let ids = UuidV7Generator::new(SystemClock);
    let expected = futures::executor::block_on(only_the_data_of_a_plugin_not_in_use_is_erased(
        &choices,
        &choices.on(without),
        [(); 2].map(|()| OrganizationId::new(ids.generate())),
        async |organization, plugin| choices.store_data(organization, plugin),
    ));
    let erased: Vec<_> = choices
        .erased_events()
        .iter()
        .map(|event| event.event_id)
        .collect();
    assert_eq!(erased, expected);
}

#[test]
fn each_project_turns_its_own_off_in_memory() {
    let choices = InMemoryPluginChoiceRepository::new();
    let ids = UuidV7Generator::new(SystemClock);
    let expected = futures::executor::block_on(each_project_turns_its_own_off(
        &choices,
        OrganizationId::new(ids.generate()),
        [(); 2].map(|()| ProjectId::new(ids.generate())),
    ));
    let turned: Vec<_> = choices
        .turned_events()
        .iter()
        .map(|event| event.event_id)
        .collect();
    assert_eq!(turned, expected);
}
