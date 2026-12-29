//! Insights module: what happened in a project (E10-2) and how it is going
//! (E10-1), both read from the events every module leaves (D96).

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
