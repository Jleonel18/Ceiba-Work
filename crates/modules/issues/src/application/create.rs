use ceiba_kernel::{Clock, IdGenerator};

use super::ports::{
    CreateOutcome, EventPublisher, InitialStatus, IssueAction, IssueRepository, ProjectAccess,
    ProjectPermission, StorageError,
};
use super::writers::may_write_now;
use crate::domain::{
    AccountId, Creation, Issue, IssueId, IssueKey, IssueType, IssueViolation, NewIssue,
    OrganizationId, ProjectId,
};

/// What a member of the project asks to create (E4-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateIssueCommand {
    pub issue_type: IssueType,
    pub title: String,
    /// Markdown; `None` for no description.
    pub description: Option<String>,
    pub parent: Option<IssueId>,
}

/// Why the issue was not created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateIssueError {
    /// The actor may not write in the project: only its admins and members
    /// may (`WriteIssues`), and only while they may work in the
    /// organization.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// The workflow of the project is not prepared yet: try again in a
    /// moment (D37).
    NotPrepared,
    /// The issue breaks a rule of the domain.
    Violation(IssueViolation),
    /// The status the issue would start in was retired since the workflow
    /// was read: the workflow changed meanwhile (D42). Read it again and
    /// retry.
    WorkflowChanged,
    Storage(StorageError),
}

impl From<StorageError> for CreateIssueError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<IssueViolation> for CreateIssueError {
    fn from(violation: IssueViolation) -> Self {
        Self::Violation(violation)
    }
}

/// An issue with its key, made with the current key of its project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyedIssue {
    pub issue: Issue,
    pub key: IssueKey,
}

/// Use case: a member of the project who may write in it creates an epic,
/// a story, a task, a bug or a subtask (E4-1, D40). It starts in the first
/// status of the to-do group of the workflow, with the actor as reporter,
/// and gets the next number of the project when it is stored.
pub struct CreateIssue<'a, R, A, S, E, C, G> {
    issues: &'a R,
    access: &'a A,
    statuses: &'a S,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, S, E, C, G> CreateIssue<'a, R, A, S, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    S: InitialStatus,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        issues: &'a R,
        access: &'a A,
        statuses: &'a S,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            issues,
            access,
            statuses,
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
        command: CreateIssueCommand,
    ) -> Result<KeyedIssue, CreateIssueError> {
        // Authorization first: whoever is not a member learns nothing, not
        // even whether what they sent was valid (D40).
        let project_key = match self
            .access
            .permission(actor, organization, project, IssueAction::Write)
            .await?
        {
            ProjectPermission::Allowed { key } => key,
            ProjectPermission::NotAllowed => return Err(CreateIssueError::NotAllowed),
            ProjectPermission::NotFound => return Err(CreateIssueError::NotFound),
        };
        let status = self
            .statuses
            .of(project)
            .await?
            .ok_or(CreateIssueError::NotPrepared)?;
        // A parent of another project is not found, before any other rule:
        // otherwise an error of the title would tell that the issue exists
        // somewhere else (D40).
        let parent = match command.parent {
            Some(parent) => Some(
                self.issues
                    .find(parent)
                    .await?
                    .filter(|parent| parent.project_id() == project)
                    .ok_or(IssueViolation::ParentNotFound)?,
            ),
            None => None,
        };
        let draft = Issue::create(
            NewIssue {
                id: IssueId::new(self.ids.generate()),
                project_id: project,
                organization_id: organization,
                project_key: &project_key,
                issue_type: command.issue_type,
                title: &command.title,
                description: command.description.as_deref(),
                parent: parent.as_ref(),
                status: &status,
            },
            Creation {
                event_id: self.ids.generate(),
                actor,
                now: self.clock.now(),
            },
        )?;
        // The actor is checked again against the copy of the writers, in
        // the transaction of the save (D46). A refusal of a copy out of date
        // is corrected by asking projects again, and the save is tried once
        // more.
        let mut rechecked = false;
        let outcome = loop {
            match self.issues.create(draft.clone(), &[actor]).await? {
                CreateOutcome::NotAWriter(account)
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
        let (issue, event) = match outcome {
            CreateOutcome::Created(created) => *created,
            CreateOutcome::StatusRetired => return Err(CreateIssueError::WorkflowChanged),
            CreateOutcome::NotAWriter(_) => return Err(CreateIssueError::NotAllowed),
            // The parent was deleted since it was read (D48).
            CreateOutcome::ParentGone => {
                return Err(IssueViolation::ParentNotFound.into());
            }
        };
        // Already stored with the issue; telling the others is best effort,
        // as in the other modules.
        let _ = self.events.publish(event).await;
        let key = issue.key(&project_key);
        Ok(KeyedIssue { issue, key })
    }
}
