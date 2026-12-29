#![allow(clippy::unwrap_used, clippy::expect_used)]

use cucumber::World;

mod activity;
mod reports;
mod support;

use support::InsightsWorld;

fn main() {
    futures::executor::block_on(
        InsightsWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
