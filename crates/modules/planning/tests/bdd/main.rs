#![allow(clippy::unwrap_used, clippy::expect_used)]

use cucumber::World;

mod closing;
mod rules;
mod steps;
mod support;
mod versions;

use support::PlanningWorld;

fn main() {
    futures::executor::block_on(
        PlanningWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
