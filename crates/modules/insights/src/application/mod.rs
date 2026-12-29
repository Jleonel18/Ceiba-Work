//! Use cases and output ports of the insights module.

mod activity;
pub mod ports;
mod reports;

pub use activity::{
    ACTIVITY_PAGE_DEFAULT, ACTIVITY_PAGE_MAX, ActivityPage, ListProjectActivity,
    ListProjectActivityError,
};
pub use reports::{ViewReports, ViewReportsError};
