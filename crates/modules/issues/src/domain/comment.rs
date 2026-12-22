//! Comments of issues (E4-4, D49): Markdown written by a member of the
//! project, kept as it was written.

use std::fmt;

use ceiba_kernel::{Id, Timestamp, is_storable};

use super::events::IssueEvent;
use super::issue::IssueId;
use super::references::{AccountId, OrganizationId, ProjectId};

/// The most characters a comment may have, counted in characters (Unicode
/// scalar values) and not in bytes (D49).
pub const MAX_COMMENT_CHARS: usize = 10_000;

/// Identifier of a [`Comment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommentId(Id);

impl CommentId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

impl fmt::Display for CommentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Why a comment cannot be written as asked (D49).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentViolation {
    /// Only spaces, tabs or line breaks: `trim` leaves nothing.
    Empty,
    /// More than [`MAX_COMMENT_CHARS`] characters.
    TooLong,
    /// The NUL character, which not every storage engine can keep.
    InvalidCharacter,
}

/// The Markdown of a comment, kept as it was written and without trimming.
/// It is never empty: one that is only spaces is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CommentBody(String);

impl CommentBody {
    fn new(text: &str) -> Result<Self, CommentViolation> {
        if text.trim().is_empty() {
            return Err(CommentViolation::Empty);
        }
        if text.chars().count() > MAX_COMMENT_CHARS {
            return Err(CommentViolation::TooLong);
        }
        if !is_storable(text) {
            return Err(CommentViolation::InvalidCharacter);
        }
        Ok(Self(text.to_owned()))
    }
}

/// What a new comment is asked to be (D49).
#[derive(Debug, Clone, Copy)]
pub struct NewComment<'a> {
    pub id: CommentId,
    pub issue_id: IssueId,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub author: AccountId,
    /// Markdown, as the member wrote it.
    pub body: &'a str,
}

/// Who writes the comment, when, and the identifier of the event it emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentCreation {
    pub event_id: Id,
    pub now: Timestamp,
}

/// A comment of an issue (E4-4, D49): Markdown written by a member of the
/// project who could write in it. It is neither edited nor deleted, and
/// mentioning someone is plain text: the notifications plugin reads it (D72).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    id: CommentId,
    issue_id: IssueId,
    author_id: AccountId,
    body: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Comment {
    /// Checks the body and builds the comment with its `CommentAdded` event
    /// (D49): Markdown kept as written, at most
    /// [`MAX_COMMENT_CHARS`] characters, written now.
    pub fn write(
        new: NewComment<'_>,
        creation: CommentCreation,
    ) -> Result<(Self, IssueEvent), CommentViolation> {
        let body = CommentBody::new(new.body)?;
        let comment = Self {
            id: new.id,
            issue_id: new.issue_id,
            author_id: new.author,
            body: body.0,
            created_at: creation.now,
            updated_at: creation.now,
        };
        let event = IssueEvent::CommentAdded {
            event_id: creation.event_id,
            organization_id: new.organization_id,
            project_id: new.project_id,
            issue_id: new.issue_id,
            comment_id: new.id,
            account_id: new.author,
            occurred_at: creation.now,
        };
        Ok((comment, event))
    }

    /// The comment as it was stored: no rule is checked again.
    pub fn restore(
        id: CommentId,
        issue_id: IssueId,
        author_id: AccountId,
        body: String,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            issue_id,
            author_id,
            body,
            created_at,
            updated_at,
        }
    }

    pub fn id(&self) -> CommentId {
        self.id
    }

    pub fn issue_id(&self) -> IssueId {
        self.issue_id
    }

    pub fn author_id(&self) -> AccountId {
        self.author_id
    }

    /// The Markdown, as it was written.
    pub fn body(&self) -> &str {
        &self.body
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use ceiba_kernel::Timestamp;

    fn new_id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-24T15:00:00.000Z").unwrap()
    }

    fn new_comment<'a>(body: &'a str) -> NewComment<'a> {
        NewComment {
            id: CommentId::new(new_id()),
            issue_id: IssueId::new(new_id()),
            organization_id: OrganizationId::new(new_id()),
            project_id: ProjectId::new(new_id()),
            author: AccountId::new(new_id()),
            body,
        }
    }

    fn write(body: &str) -> Result<(Comment, IssueEvent), CommentViolation> {
        Comment::write(
            new_comment(body),
            CommentCreation {
                event_id: new_id(),
                now: now(),
            },
        )
    }

    #[test]
    fn a_blank_comment_is_refused() {
        assert_eq!(write("   \n\t "), Err(CommentViolation::Empty));
        assert_eq!(write(""), Err(CommentViolation::Empty));
    }

    #[test]
    fn a_comment_with_the_nul_character_is_refused() {
        assert_eq!(write("a\0b"), Err(CommentViolation::InvalidCharacter));
    }

    #[test]
    fn a_comment_keeps_its_markdown_as_written() {
        let text = "  **Negrita** y `código`\n- uno\n\n  ";
        let (comment, _) = write(text).unwrap();
        assert_eq!(comment.body(), text);
    }

    #[test]
    fn the_limit_counts_characters_not_bytes() {
        let accepted = "á".repeat(MAX_COMMENT_CHARS);
        assert!(write(&accepted).is_ok());
        let refused = "á".repeat(MAX_COMMENT_CHARS + 1);
        assert_eq!(write(&refused), Err(CommentViolation::TooLong));
    }

    #[test]
    fn the_comment_carries_its_author_and_an_event_without_the_body() {
        let new = new_comment("Listo");
        let (comment, event) = Comment::write(
            new,
            CommentCreation {
                event_id: new_id(),
                now: now(),
            },
        )
        .unwrap();
        assert_eq!(comment.author_id(), new.author);
        assert_eq!(comment.created_at(), now());
        assert_eq!(comment.updated_at(), now());
        assert_eq!(event.name(), "CommentAdded");
        assert_eq!(event.issue_id(), new.issue_id);
        assert_eq!(event.actor(), new.author);
        match event {
            IssueEvent::CommentAdded {
                comment_id,
                occurred_at,
                ..
            } => {
                assert_eq!(comment_id, comment.id());
                assert_eq!(occurred_at, now());
            }
            other => panic!("expected CommentAdded, got {other:?}"),
        }
    }
}
