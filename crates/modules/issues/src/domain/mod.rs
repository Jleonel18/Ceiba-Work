//! Pure domain of the issues module: the issues of each project, their
//! types, keys, titles and hierarchy.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime.

mod events;
mod issue;
mod references;
mod retirement;
mod title;

pub use events::IssueEvent;
pub use issue::{
    Creation, Issue, IssueDraft, IssueId, IssueKey, IssueNumber, IssueType, IssueViolation,
    NewIssue,
};
pub use references::{AccountId, OrganizationId, ProjectId, ProjectKey, Status, StatusId};
pub use retirement::{
    RESERVATION_LEASE, Reservation, ReservationId, ReservationRefusal, StatusRetirement,
};
pub use title::{IssueTitle, TitleViolation};
