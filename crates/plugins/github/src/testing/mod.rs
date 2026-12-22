//! In-memory adapters and reusable port contract for tests.

mod github;
mod in_memory;
pub mod repository_store_contract;

pub use github::{FakeGitHub, FakeVault};
pub use in_memory::InMemoryRepositoryStore;
