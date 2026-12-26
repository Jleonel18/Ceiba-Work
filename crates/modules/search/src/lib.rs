//! Search module: the query language of the issues of a project (E8-1) and
//! the saved filters (E8-2).

pub mod application;
pub mod domain;
#[cfg(feature = "testing")]
pub mod testing;
