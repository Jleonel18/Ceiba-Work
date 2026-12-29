//! In-memory adapters and reusable port contracts for tests.

mod in_memory;
pub mod project_log_contract;

pub use in_memory::{InMemoryProjectAccess, InMemoryProjectLog};
