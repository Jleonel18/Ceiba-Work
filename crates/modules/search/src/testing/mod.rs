//! In-memory adapters for tests.

mod in_memory;
mod in_memory_import;

pub use in_memory::{InMemoryProjectAccess, InMemorySearchableIssues};
pub use in_memory_import::{CreatedIssue, CreatedStatus, InMemoryImportTarget};
