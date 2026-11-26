//! Test support for the crates that implement the kernel's ports (feature
//! `testing`).

mod in_memory_write_budget;
pub mod write_budget_contract;

pub use in_memory_write_budget::InMemoryWriteBudget;
