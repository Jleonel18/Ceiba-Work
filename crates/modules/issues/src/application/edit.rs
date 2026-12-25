use ceiba_kernel::{Clock, IdGenerator};

use super::create::KeyedIssue;
use super::ports::{
    EventPublisher, IssueAction, IssueRepository, PlanningSprint, PlanningVersion, ProjectAccess,
    ProjectPermission, SavedEdit, SprintInPlanning, StorageError, VersionInPlanning,
};
use super::writers::may_write_now;
use crate::domain::{
    AccountId, Blockers, EditOutcome, IssueEdit, IssueEvent, IssueField, IssueId, IssueViolation,
    OrganizationId, Priority, ProjectId, ProjectKey, SprintId, VersionId,
};

/// What a member of the project asks to change in an issue (E4-2). The
/// title, the description and every field of the story travel together:
/// an edit sets them all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditIssueCommand {
    pub issue: IssueId,
    /// The revision the edit was made from: if the issue changed since,
    /// nothing is stored (E4-2).
    pub expected_revision: u64,
    pub title: String,
    /// Markdown; `None` for no description.
    pub description: Option<String>,
    /// The epic of a story, a task or a bug, the parent of a subtask, or
    /// none.
    pub parent: Option<IssueId>,
    /// Someone who may write in the project, unless the issue already is
    /// theirs.
    pub assignee: Option<AccountId>,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    pub labels: Vec<String>,
    /// `YYYY-MM-DD`.
    pub start_date: Option<String>,
    /// `YYYY-MM-DD`.
    pub due_date: Option<String>,
    /// The sprint of a story, a task or a bug (E6-2, D55).
    pub sprint: SprintChoice,
    /// The version it is delivered in (E7-1, D84).
    pub version: VersionChoice,
    /// The issues that must be done before it (E4-9, D78). `None` keeps the
    /// ones it has: a client that does not send them never changes them by
    /// omission.
    pub blocked_by: Option<Vec<IssueId>>,
}

/// The sprint an edit asks for (E6-2, D55).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintChoice {
    /// The sprint the issue has, whatever it is: a client that does not
    /// send the sprint never moves the issue by omission.
    Keep,
    /// No sprint: the backlog.
    Backlog,
    /// That sprint, which must be an open sprint of the project unless the
    /// issue is already in it.
    In(SprintId),
}

impl SprintChoice {
    /// `Backlog` for none, `In` for a sprint.
    pub fn of(sprint: Option<SprintId>) -> Self {
        sprint.map_or(Self::Backlog, Self::In)
    }

    /// The sprint chosen for an issue that has `current` now.
    pub fn resolve(self, current: Option<SprintId>) -> Option<SprintId> {
        match self {
            Self::Keep => current,
            Self::Backlog => None,
            Self::In(sprint) => Some(sprint),
        }
    }
}

/// The version an edit asks for (E7-1, D84).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionChoice {
    /// The version the issue has: a client that does not send it never
    /// changes it by omission.
    Keep,
    /// No version.
    Nothing,
    /// That version, which must be an unreleased one of the project unless
    /// the issue is already in it.
    In(VersionId),
}

impl VersionChoice {
    /// `Nothing` for none, `In` for a version.
    pub fn of(version: Option<VersionId>) -> Self {
        version.map_or(Self::Nothing, Self::In)
    }

    /// The version chosen for an issue that has `current` now.
    pub fn resolve(self, current: Option<VersionId>) -> Option<VersionId> {
        match self {
            Self::Keep => current,
            Self::Nothing => None,
            Self::In(version) => Some(version),
        }
    }
}

/// Why the edit was not stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditIssueError {
    /// The actor may not write in the project.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue with that identifier in the project (E4-2).
    IssueNotFound,
    /// The account the issue would be assigned to may not write in the
    /// project (E4-2).
    AssigneeNotAllowed,
    /// The issue breaks a rule of the domain.
    Violation(IssueViolation),
    /// Someone else changed the issue meanwhile: read it again (E4-2).
    ChangedMeanwhile,
    /// The sprint the issue would go to is closed (E6-2, D55).
    SprintClosed,
    /// The version the issue would go to is released (E7-1, D84).
    VersionReleased,
    Storage(StorageError),
}

impl From<StorageError> for EditIssueError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<IssueViolation> for EditIssueError {
    fn from(violation: IssueViolation) -> Self {
        Self::Violation(violation)
    }
}

/// An edit that passed every rule and has not been stored yet.
pub(super) struct CheckedEdit {
    project_key: ProjectKey,
    expected_revision: u64,
    edited: EditOutcome,
    /// Whoever it is assigned to with this edit, if it was not theirs.
    new_assignee: Option<AccountId>,
}

/// Use case: a member of the project who may write in it edits an issue
/// (E4-2). The edit is applied only if the issue is still at the revision
/// the interface read, and every changed field emits `IssueFieldChanged`.
pub struct EditIssue<'a, R, A, S, V, E, C, G> {
    issues: &'a R,
    access: &'a A,
    sprints: &'a S,
    versions: &'a V,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, S, V, E, C, G> EditIssue<'a, R, A, S, V, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    S: PlanningSprint,
    V: PlanningVersion,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        issues: &'a R,
        access: &'a A,
        sprints: &'a S,
        versions: &'a V,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            issues,
            access,
            sprints,
            versions,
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
        command: EditIssueCommand,
    ) -> Result<KeyedIssue, EditIssueError> {
        let checked = self.check(actor, organization, project, command).await?;
        self.save(actor, organization, project, checked).await
    }

    /// Everything [`EditIssue::execute`] checks before it stores, without
    /// storing anything. A change of many issues asks it before moving an
    /// issue, so that an edit that would be refused does not leave it moved
    /// (E8-4).
    pub(super) async fn check(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        command: EditIssueCommand,
    ) -> Result<CheckedEdit, EditIssueError> {
        // Authorization first, as when creating (D40, D43).
        let project_key = match self
            .access
            .permission(actor, organization, project, IssueAction::Write)
            .await?
        {
            ProjectPermission::Allowed { key } => key,
            ProjectPermission::NotAllowed => return Err(EditIssueError::NotAllowed),
            ProjectPermission::NotFound => return Err(EditIssueError::NotFound),
        };
        let issue = self
            .issues
            .find(command.issue)
            .await?
            .filter(|issue| {
                issue.project_id() == project && issue.organization_id() == organization
            })
            .ok_or(EditIssueError::IssueNotFound)?;
        if issue.revision() != command.expected_revision {
            return Err(EditIssueError::ChangedMeanwhile);
        }
        // The parent, before any other rule of the fields: one of another
        // project is not found either (D40).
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
        // A sprint the issue goes to now must be an open sprint of the
        // project; one it already has is kept as it is (E6-2, D55). The rule
        // of the type answers first: an epic or a subtask has no sprint of
        // its own, whatever planning would say of it.
        let sprint = command.sprint.resolve(issue.sprint_id());
        if let Some(sprint) = sprint
            && issue.sprint_id() != Some(sprint)
        {
            issue.check_sprint()?;
            match self.sprints.find(project, sprint).await? {
                SprintInPlanning::Open => {}
                SprintInPlanning::Closed => return Err(EditIssueError::SprintClosed),
                SprintInPlanning::Missing => return Err(IssueViolation::SprintNotFound.into()),
            }
        }
        // The version, by the same rules as the sprint (E7-1, D84).
        let version = command.version.resolve(issue.version_id());
        if let Some(version) = version
            && issue.version_id() != Some(version)
        {
            issue.check_version()?;
            match self.versions.find(project, version).await? {
                VersionInPlanning::Open => {}
                VersionInPlanning::Released => return Err(EditIssueError::VersionReleased),
                VersionInPlanning::Missing => return Err(IssueViolation::VersionNotFound.into()),
            }
        }
        // The issues that block it, each read once: one of another project
        // is not found either (E4-9, D78). How many there may be is checked
        // before reading them.
        let blockers = match command.blocked_by {
            Some(blockers) => {
                let mut found = Vec::new();
                for blocker in Blockers::new(blockers)?.as_slice() {
                    found.push(
                        self.issues
                            .find(*blocker)
                            .await?
                            .filter(|blocker| blocker.project_id() == project)
                            .ok_or(IssueViolation::BlockerNotFound)?,
                    );
                }
                Some(found)
            }
            None => None,
        };
        // Whoever it is assigned to now; who it was assigned to already is
        // kept, even after leaving the project, or nobody could edit it.
        let new_assignee = command
            .assignee
            .filter(|assignee| issue.assignee_id() != Some(*assignee));
        if let Some(assignee) = new_assignee {
            // The same question the projects module answers for the actor
            // (D26): the assignee must be able to write in the project.
            if !matches!(
                self.access
                    .permission(assignee, organization, project, IssueAction::Write)
                    .await?,
                ProjectPermission::Allowed { .. }
            ) {
                return Err(EditIssueError::AssigneeNotAllowed);
            }
        }
        let now = self.clock.now();
        let edited = issue.edit(
            IssueEdit {
                title: &command.title,
                description: command.description.as_deref(),
                assignee: command.assignee,
                priority: command.priority,
                points: command.points,
                parent: parent.as_ref(),
                labels: &command.labels,
                start_date: command.start_date.as_deref(),
                due_date: command.due_date.as_deref(),
                sprint,
                version,
                blockers: blockers.as_deref(),
            },
            now,
        )?;
        Ok(CheckedEdit {
            project_key,
            expected_revision: command.expected_revision,
            edited,
            new_assignee,
        })
    }

    async fn save(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        checked: CheckedEdit,
    ) -> Result<KeyedIssue, EditIssueError> {
        let CheckedEdit {
            project_key,
            expected_revision,
            edited,
            new_assignee,
        } = checked;
        let changes = edited.changes;
        if changes.is_empty() {
            // Nothing changed: no event and no new revision (E4-2).
            let key = edited.issue.key(&project_key);
            return Ok(KeyedIssue {
                issue: edited.issue,
                key,
            });
        }
        // Checked again against the copy of the writers, in the transaction
        // of the save (D46): the actor, and whoever it is assigned to now.
        let mut writers = vec![actor];
        writers.extend(new_assignee.filter(|assignee| *assignee != actor));
        let events: Vec<IssueEvent> = changes
            .iter()
            .map(|change| IssueEvent::IssueFieldChanged {
                event_id: self.ids.generate(),
                organization_id: organization,
                project_id: project,
                issue_id: edited.issue.id(),
                revision: edited.issue.revision(),
                field: change.field,
                old_value: change.old.clone(),
                new_value: change.new.clone(),
                account_id: actor,
                occurred_at: edited.issue.updated_at(),
            })
            .collect();
        // A refusal of a copy out of date is corrected by asking projects
        // again, and the save is tried once more for that account (D46).
        let mut rechecked: Vec<AccountId> = Vec::new();
        let saved = loop {
            match self
                .issues
                .edit(edited.issue.clone(), expected_revision, &events, &writers)
                .await?
            {
                SavedEdit::NotAWriter(account)
                    if !rechecked.contains(&account)
                        && may_write_now(
                            self.issues,
                            self.access,
                            account,
                            organization,
                            project,
                        )
                        .await? =>
                {
                    rechecked.push(account);
                }
                saved => break saved,
            }
        };
        let issue = match saved {
            SavedEdit::Saved(issue) => *issue,
            SavedEdit::Stale => return Err(EditIssueError::ChangedMeanwhile),
            // The parent was deleted since it was read (D48).
            SavedEdit::ParentGone => return Err(IssueViolation::ParentNotFound.into()),
            // An issue that blocks it was deleted since it was read (D78):
            // the asker chose it, or the issue is no longer as it was read.
            SavedEdit::BlockerGone => {
                return Err(
                    if changes
                        .iter()
                        .any(|change| change.field == IssueField::BlockedBy)
                    {
                        IssueViolation::BlockerNotFound.into()
                    } else {
                        EditIssueError::ChangedMeanwhile
                    },
                );
            }
            SavedEdit::BlockedInCircle => return Err(IssueViolation::BlockedInCircle.into()),
            // The sprint was closed after planning answered (D56).
            SavedEdit::SprintClosed => return Err(EditIssueError::SprintClosed),
            // The version was released after planning answered (D84).
            SavedEdit::VersionReleased => return Err(EditIssueError::VersionReleased),
            // The actor first: whoever lost the right to write learns it
            // rather than a complaint about the assignee.
            SavedEdit::NotAWriter(account) if account == actor => {
                return Err(EditIssueError::NotAllowed);
            }
            SavedEdit::NotAWriter(_) => return Err(EditIssueError::AssigneeNotAllowed),
        };
        for event in events {
            // Already stored with the issue; telling the others is best
            // effort, as in the other modules.
            let _ = self.events.publish(event).await;
        }
        let key = issue.key(&project_key);
        Ok(KeyedIssue { issue, key })
    }
}
