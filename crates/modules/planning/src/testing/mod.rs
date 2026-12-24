//! In-memory adapters and reusable port contracts for tests.

mod in_memory;
mod in_memory_versions;
pub mod sprint_repository_contract;
pub mod version_repository_contract;

pub use in_memory::InMemorySprintRepository;
pub use in_memory_versions::InMemoryVersionRepository;
