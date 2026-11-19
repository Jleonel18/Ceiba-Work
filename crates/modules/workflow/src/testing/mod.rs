//! Test support, behind the `testing` feature: an in-memory adapter of the
//! repository port and the contract every adapter of it must honour.
//!
//! It lives in the library, not under `tests/`, so the crate that
//! implements the port with SQL can run the same contract against it.

// Test code: a poisoned lock or a failed step must stop the test at once.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod in_memory;
pub mod workflow_repository_contract;

pub use in_memory::InMemoryWorkflowRepository;
