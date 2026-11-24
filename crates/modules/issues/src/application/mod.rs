//! Application layer of the issues module: the use cases plus the output
//! ports they need.
//!
//! Authorization happens here. Projects belong to the projects module, so
//! whether an actor may write in a project is asked through the
//! [`ports::ProjectAccess`] port, which the composition root implements
//! with `CheckProjectPermission` (D26, D40).

mod add_comment;
mod create;
mod delete;
mod edit;
mod list;
mod list_comments;
pub mod ports;
mod retirement;
mod transition;
mod writers;

pub use add_comment::{AddComment, AddCommentCommand, AddCommentError};
pub use create::{CreateIssue, CreateIssueCommand, CreateIssueError, KeyedIssue};
pub use delete::{DeleteIssue, DeleteIssueError};
pub use edit::{EditIssue, EditIssueCommand, EditIssueError};
pub use list::{ListIssues, ListIssuesError};
pub use list_comments::{ListIssueComments, ListIssueCommentsError};
pub use retirement::RetireStatus;
pub use transition::{TransitionIssue, TransitionIssueCommand, TransitionIssueError};
pub use writers::RecordWriter;
