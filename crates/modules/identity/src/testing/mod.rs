//! Test support, behind the `testing` feature: in-memory adapters of the
//! ports and the contract every adapter of a port must honour.
//!
//! It lives in the library, not under `tests/`, so the crates that implement
//! the ports (SQL storage) can run the same contract against their adapters.

// Test code: a poisoned lock or a failed step must stop the test at once.
#![allow(clippy::unwrap_used, clippy::expect_used)]

pub mod account_repository_contract;
mod in_memory;

pub use in_memory::InMemoryAccountRepository;
