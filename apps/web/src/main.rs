//! The web interface of Ceiba Work (D31): Leptos views over the state of
//! `ceiba-ui` (D34), compiled to WASM and served by the Ceiba server from the
//! same origin as its API (D27).

mod address;
mod browser;
mod http;
mod markdown;
mod storage;
mod store;
mod texts;
mod time;
mod view;

fn main() {
    leptos::mount::mount_to_body(view::Root);
}
