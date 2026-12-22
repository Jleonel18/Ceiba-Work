//! In-memory adapters and reusable port contract for tests.

pub mod connection_store_contract;
mod in_memory;
mod provider;

pub use in_memory::InMemoryConnectionStore;
pub use provider::{FakeKeyVault, FakeProvider};
