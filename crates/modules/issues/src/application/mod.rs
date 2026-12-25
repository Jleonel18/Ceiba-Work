//! Application layer of the issues module: the use cases plus the output
//! ports they need.
//!
//! Authorization happens here. Projects belong to the projects module, so
//! whether an actor may write in a project is asked through the
//! [`ports::ProjectAccess`] port, which the composition root implements
//! with `CheckProjectPermission` (D26, D40).

mod add_comment;
mod attachments;
mod bulk;
mod create;
mod delete;
mod describe;
mod edit;
mod history;
mod list;
mod list_comments;
mod list_watchers;
mod open_issues;
pub mod ports;
mod rank;
mod release;
mod retirement;
mod transition;
mod unwatch;
mod watch;
mod writers;

pub use add_comment::{AddComment, AddCommentCommand, AddCommentError};
pub use attachments::{
    AttachFile, AttachFileCommand, AttachmentError, ListAttachments, ReadAttachment,
    RemoveAttachment,
};
pub use bulk::{
    BulkError, BulkFailure, BulkOutcome, ChangeIssues, ChangeIssuesCommand, Choice, DeleteIssues,
    IssuesChange, MAX_BULK_ISSUES,
};
pub use create::{CreateIssue, CreateIssueCommand, CreateIssueError, KeyedIssue};
pub use delete::{DeleteIssue, DeleteIssueError};
pub use describe::{DescribeIssue, IssueDescription, IssueText};
pub use edit::{EditIssue, EditIssueCommand, EditIssueError, SprintChoice, VersionChoice};
pub use history::{
    HISTORY_PAGE_DEFAULT, HISTORY_PAGE_MAX, HistoryPage, ListIssueHistory, ListIssueHistoryError,
};
pub use list::{ListIssues, ListIssuesError};
pub use list_comments::{ListIssueComments, ListIssueCommentsError};
pub use list_watchers::{ListIssueWatchers, ListIssueWatchersError};
pub use open_issues::VersionOpenIssues;
pub use rank::{RankIssue, RankIssueCommand, RankIssueError};
pub use release::{ClosedSprint, RecordReleasedVersion, ReleaseClosedSprint, ReleasedVersion};
pub use retirement::RetireStatus;
pub use transition::{TransitionIssue, TransitionIssueCommand, TransitionIssueError};
pub use unwatch::{UnwatchIssue, UnwatchIssueError};
pub use watch::{WatchIssue, WatchIssueError};
pub use writers::RecordWriter;
