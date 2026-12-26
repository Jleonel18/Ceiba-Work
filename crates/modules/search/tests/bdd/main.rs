#![allow(clippy::unwrap_used, clippy::expect_used)]

use cucumber::World;

mod exporting;
mod filters;
mod importing;
mod language;
mod searching;
mod support;

use support::SearchWorld;

fn main() {
    futures::executor::block_on(
        SearchWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
