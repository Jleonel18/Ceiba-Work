use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess, ProjectPermission, SavedComment,
    StorageError,
};
use super::writers::may_write_now;
use crate::domain::{
    AccountId, Comment, CommentCreation, CommentId, CommentViolation, IssueId, NewComment,
    OrganizationId, ProjectId,
};

/// What a member of the project asks to comment (E4-4, D49).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddCommentCommand {
    pub issue: IssueId,
    /// Markdown, as it was written.
    pub body: String,
}

/// Why the comment was not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddCommentError {
    /// The actor may not write in the project: only its admins and members
    /// may (`WriteIssues`).
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project: it does
    /// not exist, belongs to another project or was deleted (D48).
    IssueNotFound,
    /// The comment breaks a rule of the domain: empty or too long.
    Violation(CommentViolation),
    Storage(StorageError),
}

impl From<StorageError> for AddCommentError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<CommentViolation> for AddCommentError {
    fn from(violation: CommentViolation) -> Self {
        Self::Violation(violation)
    }
}

/// Use case: a member of the project who may write in it comments on an
/// issue (E4-4, D49). The body is Markdown kept as written; the author is
/// the actor, and commenting does not change the issue, its revision or its
/// last update. It emits `CommentAdded` without the body.
pub struct AddComment<'a, R, A, E, C, G> {
    issues: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> AddComment<'a, R, A, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(issues: &'a R, access: &'a A, events: &'a E, clock: &'a C, ids: &'a G) -> Self {
        Self {
            issues,
            access,
            events,
            clock,
            ids,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        command: AddCommentCommand,
    ) -> Result<Comment, AddCommentError> {
        // Authorization first, as for every other change of an issue: who is
        // not a member learns nothing, not even whether the issue exists or
        // whether the text is valid (D40, D49).
        match self
            .access
            .permission(actor, organization, project, IssueAction::Write)
            .await?
        {
            ProjectPermission::Allowed { .. } => {}
            ProjectPermission::NotAllowed => return Err(AddCommentError::NotAllowed),
            ProjectPermission::NotFound => return Err(AddCommentError::NotFound),
        }
        // A task of another project is not found, before the rules of the
        // body: an error of the text would tell that the issue exists
        // somewhere else (D49).
        self.issues
            .find(command.issue)
            .await?
            .filter(|issue| {
                issue.project_id() == project && issue.organization_id() == organization
            })
            .ok_or(AddCommentError::IssueNotFound)?;
        let (comment, event) = Comment::write(
            NewComment {
                id: CommentId::new(self.ids.generate()),
                issue_id: command.issue,
                organization_id: organization,
                project_id: project,
                author: actor,
                body: &command.body,
            },
            CommentCreation {
                event_id: self.ids.generate(),
                now: self.clock.now(),
            },
        )?;
        // The actor is checked again against the copy of the writers, in the
        // transaction of the save (D46). A refusal of a copy out of date is
        // corrected by asking projects again, and the save is tried once
        // more.
        let mut rechecked = false;
        let outcome = loop {
            match self
                .issues
                .add_comment(comment.clone(), event.clone(), &[actor])
                .await?
            {
                SavedComment::NotAWriter(account)
                    if !rechecked
                        && may_write_now(
                            self.issues,
                            self.access,
                            account,
                            organization,
                            project,
                        )
                        .await? =>
                {
                    rechecked = true;
                }
                outcome => break outcome,
            }
        };
        match outcome {
            SavedComment::Saved(saved) => {
                let (comment, event) = *saved;
                // Already stored with the comment; telling the others is
                // best effort, as in the other cases.
                let _ = self.events.publish(event).await;
                Ok(comment)
            }
            SavedComment::IssueGone => Err(AddCommentError::IssueNotFound),
            SavedComment::NotAWriter(_) => Err(AddCommentError::NotAllowed),
        }
    }
}
