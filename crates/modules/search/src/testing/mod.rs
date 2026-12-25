//! In-memory adapters and reusable port contracts for tests.

mod in_memory;
mod in_memory_filters;
mod in_memory_import;
pub mod saved_filter_repository_contract;

pub use in_memory::{InMemoryProjectAccess, InMemorySearchableIssues};
pub use in_memory_filters::{InMemorySavedFilterRepository, SilentFilterEvents};
pub use in_memory_import::{CreatedIssue, CreatedStatus, InMemoryImportTarget};
