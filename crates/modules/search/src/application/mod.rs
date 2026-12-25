//! Use cases and output ports of the search module.

pub mod ports;
mod search;

pub use search::{FoundIssues, SearchIssues, SearchIssuesError};
