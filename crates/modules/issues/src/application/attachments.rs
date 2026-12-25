//! The files of an issue (E4-6, D82): attach, list, read and remove.

use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    EventPublisher, IssueAction, IssueRepository, ProjectAccess, ProjectPermission,
    RemovedAttachment, SavedAttachment, StorageError,
};
use super::writers::may_write_now;
use crate::domain::{
    AccountId, Attachment, AttachmentId, AttachmentRemoval, AttachmentViolation, IssueId,
    NewAttachment, OrganizationId, ProjectId,
};

/// The file a member of the project asks to attach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachFileCommand<'a> {
    pub issue: IssueId,
    pub file_name: &'a str,
    pub content: &'a [u8],
}

/// Why something asked about the files of an issue was not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentError {
    /// The actor may not do it in the project: attaching and removing ask
    /// for `WriteIssues`, and the rest for `ViewProject`.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue that is seen has that identifier in the project: it does
    /// not exist, belongs to another project or was deleted (D48).
    IssueNotFound,
    /// The issue does not have that file, or not any more.
    AttachmentNotFound,
    /// The issue has as many as it may.
    TooMany,
    /// The files of the organization would weigh more than they may.
    OrganizationFull,
    /// The file breaks a rule of the domain.
    Violation(AttachmentViolation),
    Storage(StorageError),
}

impl From<StorageError> for AttachmentError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<AttachmentViolation> for AttachmentError {
    fn from(violation: AttachmentViolation) -> Self {
        Self::Violation(violation)
    }
}

/// Authorization first (D40): who is not a member learns nothing, not even
/// whether the issue exists. Then the issue, which must be of the project.
async fn issue_for<R: IssueRepository, A: ProjectAccess>(
    issues: &R,
    access: &A,
    actor: AccountId,
    (organization, project, issue): (OrganizationId, ProjectId, IssueId),
    action: IssueAction,
) -> Result<(), AttachmentError> {
    match access
        .permission(actor, organization, project, action)
        .await?
    {
        ProjectPermission::Allowed { .. } => {}
        ProjectPermission::NotAllowed => return Err(AttachmentError::NotAllowed),
        ProjectPermission::NotFound => return Err(AttachmentError::NotFound),
    }
    issues
        .find(issue)
        .await?
        .filter(|issue| issue.project_id() == project && issue.organization_id() == organization)
        .map(|_| ())
        .ok_or(AttachmentError::IssueNotFound)
}

/// Use case: a member of the project who may write in it attaches a file to
/// an issue (E4-6, D82). It changes neither the issue nor its revision, and
/// emits `AttachmentAdded` with the name of the file.
pub struct AttachFile<'a, R, A, E, C, G> {
    issues: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
    room: Option<u64>,
}

impl<'a, R, A, E, C, G> AttachFile<'a, R, A, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    /// `room` is how many bytes all the files of an organization may weigh
    /// together; `None` for no limit.
    pub fn new(
        issues: &'a R,
        access: &'a A,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
        room: Option<u64>,
    ) -> Self {
        Self {
            issues,
            access,
            events,
            clock,
            ids,
            room,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        command: AttachFileCommand<'_>,
    ) -> Result<Attachment, AttachmentError> {
        let place = (organization, project, command.issue);
        issue_for(self.issues, self.access, actor, place, IssueAction::Write).await?;
        let (attachment, event) = Attachment::attach(
            NewAttachment {
                id: AttachmentId::new(self.ids.generate()),
                issue_id: command.issue,
                organization_id: organization,
                project_id: project,
                uploader: actor,
                file_name: command.file_name,
                content: command.content,
            },
            self.ids.generate(),
            self.clock.now(),
        )?;
        // Checked again in the transaction of the save, and tried once more
        // if the copy of the writers was out of date (D46).
        let mut rechecked = false;
        loop {
            let saved = self
                .issues
                .add_attachment(
                    attachment.clone(),
                    command.content,
                    event.clone(),
                    &[actor],
                    self.room,
                )
                .await?;
            match saved {
                SavedAttachment::Saved(saved) => {
                    let (attachment, event) = *saved;
                    // Already stored; telling the others is best effort.
                    let _ = self.events.publish(event).await;
                    return Ok(attachment);
                }
                SavedAttachment::IssueGone => return Err(AttachmentError::IssueNotFound),
                SavedAttachment::TooMany => return Err(AttachmentError::TooMany),
                SavedAttachment::OrganizationFull => return Err(AttachmentError::OrganizationFull),
                SavedAttachment::NotAWriter(account) => {
                    if rechecked
                        || !may_write_now(self.issues, self.access, account, organization, project)
                            .await?
                    {
                        return Err(AttachmentError::NotAllowed);
                    }
                    rechecked = true;
                }
            }
        }
    }
}

/// Query use case: whoever may see the project sees the files of an issue,
/// from the oldest to the newest, without their content (E4-6, D82).
pub struct ListAttachments<'a, R, A> {
    issues: &'a R,
    access: &'a A,
}

impl<'a, R: IssueRepository, A: ProjectAccess> ListAttachments<'a, R, A> {
    pub fn new(issues: &'a R, access: &'a A) -> Self {
        Self { issues, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
    ) -> Result<Vec<Attachment>, AttachmentError> {
        let place = (organization, project, issue);
        issue_for(self.issues, self.access, actor, place, IssueAction::View).await?;
        self.issues
            .list_attachments(issue)
            .await?
            .ok_or(AttachmentError::IssueNotFound)
    }
}

/// Query use case: whoever may see the project reads the content of a file
/// of an issue (E4-6, D82).
pub struct ReadAttachment<'a, R, A> {
    issues: &'a R,
    access: &'a A,
}

impl<'a, R: IssueRepository, A: ProjectAccess> ReadAttachment<'a, R, A> {
    pub fn new(issues: &'a R, access: &'a A) -> Self {
        Self { issues, access }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
        attachment: AttachmentId,
    ) -> Result<(Attachment, Vec<u8>), AttachmentError> {
        let place = (organization, project, issue);
        issue_for(self.issues, self.access, actor, place, IssueAction::View).await?;
        self.issues
            .read_attachment(issue, attachment)
            .await?
            .ok_or(AttachmentError::AttachmentNotFound)
    }
}

/// Use case: a member of the project who may write in it removes a file of
/// an issue, whoever attached it (E4-6, D82). Its content is deleted for
/// good. It emits `AttachmentRemoved` with the name it had.
pub struct RemoveAttachment<'a, R, A, E, C, G> {
    issues: &'a R,
    access: &'a A,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, E, C, G> RemoveAttachment<'a, R, A, E, C, G>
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
        issue: IssueId,
        attachment: AttachmentId,
    ) -> Result<(), AttachmentError> {
        let place = (organization, project, issue);
        issue_for(self.issues, self.access, actor, place, IssueAction::Write).await?;
        let event = self
            .issues
            .list_attachments(issue)
            .await?
            .ok_or(AttachmentError::IssueNotFound)?
            .iter()
            .find(|stored| stored.id() == attachment)
            .ok_or(AttachmentError::AttachmentNotFound)?
            .removed(AttachmentRemoval {
                event_id: self.ids.generate(),
                organization_id: organization,
                project_id: project,
                actor,
                now: self.clock.now(),
            });
        let mut rechecked = false;
        loop {
            match self
                .issues
                .remove_attachment(attachment, event.clone(), &[actor])
                .await?
            {
                RemovedAttachment::Removed(event) => {
                    let _ = self.events.publish(*event).await;
                    return Ok(());
                }
                RemovedAttachment::Gone => return Err(AttachmentError::AttachmentNotFound),
                RemovedAttachment::NotAWriter(account) => {
                    if rechecked
                        || !may_write_now(self.issues, self.access, account, organization, project)
                            .await?
                    {
                        return Err(AttachmentError::NotAllowed);
                    }
                    rechecked = true;
                }
            }
        }
    }
}
