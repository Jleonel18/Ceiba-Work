//! In-memory adapter and reusable port contract for tests.

mod in_memory;
pub mod plugin_choice_repository_contract;
mod programs;

pub use in_memory::InMemoryPluginChoiceRepository;
pub use programs::InMemoryPrograms;
