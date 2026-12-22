//! The in-memory adapter keeps the contract of its port.

use ceiba_kernel::{Clock as _, IdGenerator as _, SystemClock, UuidV7Generator};
use ceiba_plugins::domain::{OrganizationId, PluginsChosen};
use ceiba_plugins::testing::InMemoryPluginChoiceRepository;
use ceiba_plugins::testing::plugin_choice_repository_contract::choices_are_saved_one_after_the_other;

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
