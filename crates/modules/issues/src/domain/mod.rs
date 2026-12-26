//! Pure domain of the issues module: the issues of each project, their
//! types, keys, titles and hierarchy.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime.

mod attachment;
mod comment;
mod deletion;
mod dependency;
mod events;
mod fields;
mod issue;
mod rank;
mod references;
mod release;
mod retirement;
mod title;
mod transition;
mod watcher;

pub use attachment::{
    Attachment, AttachmentId, AttachmentRemoval, AttachmentViolation, FileKind,
    MAX_ATTACHMENT_BYTES, MAX_ATTACHMENTS, MAX_FILE_NAME_CHARS, NewAttachment,
};
pub use comment::{
    Comment, CommentCreation, CommentId, CommentViolation, MAX_COMMENT_CHARS, NewComment,
};
pub use deletion::IssueDeletion;
pub use dependency::{Blockers, Dependency, MAX_BLOCKERS, waits_in_circle};
pub use events::{HISTORY_KINDS, IssueEvent};
pub use fields::{
    DateViolation, FieldChange, IssueDate, IssueField, IssuePoints, Label, LabelViolation, Labels,
    MAX_LABEL_CHARS, MAX_LABELS, Priority, relabelled,
};
pub use issue::{
    Creation, EditOutcome, Issue, IssueDraft, IssueEdit, IssueId, IssueKey, IssueNumber, IssueType,
    IssueViolation, NewIssue,
};
pub use rank::{Rank, RankViolation};
pub use references::{
    AccountId, OrganizationId, ProjectId, ProjectKey, SprintId, Status, StatusId, VersionId,
};
pub use release::{SprintRelease, VersionRelease};
pub use retirement::{RetireAnswer, RetirementDecision, RetirementMark, StatusRetirement};
pub use title::{IssueTitle, TitleViolation};
pub use transition::{
    IssueTransition, NeighbourFacts, NeighbourScope, NotInPlan, Placement, rank_for,
};
pub use watcher::Watcher;
