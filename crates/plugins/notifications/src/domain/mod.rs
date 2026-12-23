//! Domain of the notifications plugin: who is told of what.

mod activity;
mod mention;
mod notification;
mod references;

pub use activity::{Activity, IssueNow, What};
pub use mention::{MAX_MENTIONS, mentions};
pub use notification::{Notification, Reason};
pub use references::{AccountId, CommentId, IssueId, NotificationId, OrganizationId, ProjectId};
