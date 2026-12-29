//! Changing and deleting many issues at once (E8-4).
//!
//! There are no rules of their own here: each issue goes through
//! [`EditIssue`], [`TransitionIssue`] and [`DeleteIssue`], so every rule,
//! event and check of theirs holds. It is not all or nothing: each issue
//! ends done, or refused with the reason of the use case that refused it.

use std::collections::HashSet;

use ceiba_kernel::{Clock, IdGenerator};

use super::create::KeyedIssue;
use super::delete::{DeleteIssue, DeleteIssueError};
use super::edit::{EditIssue, EditIssueCommand, EditIssueError, SprintChoice, VersionChoice};
use super::ports::{
    EventPublisher, IssueAction, IssueRepository, PlanningSprint, PlanningVersion, ProjectAccess,
    ProjectPermission, ProjectRules, StorageError, WorkflowStatus,
};
use super::transition::{TransitionIssue, TransitionIssueCommand, TransitionIssueError};
use crate::domain::{
    AccountId, Issue, IssueId, OrganizationId, Placement, Priority, ProjectId, ProjectKey,
    StatusId, relabelled,
};

/// How many issues may be changed or deleted at once (E8-4).
pub const MAX_BULK_ISSUES: usize = 200;

/// What a change of many issues asks of one field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Choice<T> {
    /// Each issue keeps what it has.
    #[default]
    Keep,
    Set(T),
}

impl<T> Choice<T> {
    fn resolve(self, current: T) -> T {
        match self {
            Self::Keep => current,
            Self::Set(value) => value,
        }
    }
}

/// What a change of many issues asks of each one: only what is chosen
/// changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuesChange {
    /// The status it moves to, from the one it is in.
    pub status: Choice<StatusId>,
    /// `Set(None)` leaves it unassigned.
    pub assignee: Choice<Option<AccountId>>,
    /// `Set(None)` leaves it without priority.
    pub priority: Choice<Option<Priority>>,
    pub sprint: SprintChoice,
    pub version: VersionChoice,
    /// Added after removing those of `remove_labels`.
    pub add_labels: Vec<String>,
    pub remove_labels: Vec<String>,
}

impl Default for IssuesChange {
    /// Nothing chosen.
    fn default() -> Self {
        Self {
            status: Choice::Keep,
            assignee: Choice::Keep,
            priority: Choice::Keep,
            sprint: SprintChoice::Keep,
            version: VersionChoice::Keep,
            add_labels: Vec::new(),
            remove_labels: Vec::new(),
        }
    }
}

impl IssuesChange {
    /// Whether it asks for more than a move.
    fn edits_fields(&self) -> bool {
        let without_status = Self {
            status: Choice::Keep,
            ..self.clone()
        };
        without_status != Self::default()
    }

    /// The edit that gives the issue, as it is now, what was chosen.
    fn edit_of(&self, issue: &Issue) -> EditIssueCommand {
        EditIssueCommand {
            issue: issue.id(),
            expected_revision: issue.revision(),
            title: issue.title().as_str().to_owned(),
            description: issue.description().map(str::to_owned),
            parent: issue.parent_id(),
            assignee: self.assignee.resolve(issue.assignee_id()),
            priority: self.priority.resolve(issue.priority()),
            points: issue.points().map(|points| points.get()),
            labels: relabelled(issue.labels(), &self.remove_labels, &self.add_labels),
            start_date: issue.start_date().map(|date| date.to_string()),
            due_date: issue.due_date().map(|date| date.to_string()),
            sprint: self.sprint,
            version: self.version,
            blocked_by: None,
        }
    }
}

/// The issues to change, and what to change in them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeIssuesCommand {
    pub issues: Vec<IssueId>,
    pub change: IssuesChange,
}

/// Why one of the issues was not changed or deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkFailure {
    Edit(EditIssueError),
    Move(TransitionIssueError),
    Delete(DeleteIssueError),
}

impl BulkFailure {
    fn changed_meanwhile(&self) -> bool {
        matches!(
            self,
            Self::Edit(EditIssueError::ChangedMeanwhile)
                | Self::Move(TransitionIssueError::ChangedMeanwhile)
        )
    }

    fn storage(&self) -> Option<&StorageError> {
        match self {
            Self::Edit(EditIssueError::Storage(error))
            | Self::Move(TransitionIssueError::Storage(error))
            | Self::Delete(DeleteIssueError::Storage(error)) => Some(error),
            _ => None,
        }
    }
}

impl From<EditIssueError> for BulkFailure {
    fn from(error: EditIssueError) -> Self {
        Self::Edit(error)
    }
}

impl From<TransitionIssueError> for BulkFailure {
    fn from(error: TransitionIssueError) -> Self {
        Self::Move(error)
    }
}

/// What became of each issue, each list in the order they were asked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BulkOutcome {
    /// The issues changed, as they are now, or deleted, as they were. One
    /// that already was as asked is here too.
    pub issues: Vec<KeyedIssue>,
    pub failed: Vec<(IssueId, BulkFailure)>,
}

impl BulkOutcome {
    /// Adds what became of one issue. A failure of the storage is not of
    /// that issue: it stops everything, and what was done stays.
    fn add(
        &mut self,
        issue: IssueId,
        result: Result<KeyedIssue, BulkFailure>,
    ) -> Result<(), BulkError> {
        match result {
            Ok(done) => self.issues.push(done),
            Err(failure) => {
                if let Some(error) = failure.storage() {
                    return Err(BulkError::Storage(error.clone()));
                }
                self.failed.push((issue, failure));
            }
        }
        Ok(())
    }
}

/// Why nothing was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkError {
    /// The actor may not change many issues of the project.
    NotAllowed,
    /// No such project, or the actor is not a member of it (E2-2).
    NotFound,
    /// No issue was chosen.
    NoIssues,
    /// More than [`MAX_BULK_ISSUES`] issues.
    TooMany,
    /// Nothing was asked to change.
    NoChange,
    /// The storage failed: unlike the others, it may happen after some
    /// issues were done.
    Storage(StorageError),
}

impl From<StorageError> for BulkError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// The permission to change or delete many issues (`DeleteIssues`), asked
/// once before anything else; the answer is the key of the project.
async fn permission<A: ProjectAccess>(
    access: &A,
    actor: AccountId,
    organization: OrganizationId,
    project: ProjectId,
) -> Result<ProjectKey, BulkError> {
    match access
        .permission(actor, organization, project, IssueAction::Delete)
        .await?
    {
        ProjectPermission::Allowed { key } => Ok(key),
        ProjectPermission::NotAllowed => Err(BulkError::NotAllowed),
        ProjectPermission::NotFound => Err(BulkError::NotFound),
    }
}

/// The issues chosen, each one once, in the order they were asked.
fn chosen(issues: Vec<IssueId>) -> Result<Vec<IssueId>, BulkError> {
    let mut seen = HashSet::new();
    let issues: Vec<IssueId> = issues
        .into_iter()
        .filter(|issue| seen.insert(*issue))
        .collect();
    match issues.len() {
        0 => Err(BulkError::NoIssues),
        1..=MAX_BULK_ISSUES => Ok(issues),
        _ => Err(BulkError::TooMany),
    }
}

/// The issue of the project with that identifier; one of another project is
/// not found.
async fn find_in_project<R: IssueRepository>(
    issues: &R,
    organization: OrganizationId,
    project: ProjectId,
    issue: IssueId,
) -> Result<Option<Issue>, StorageError> {
    Ok(issues
        .find(issue)
        .await?
        .filter(|issue| issue.project_id() == project && issue.organization_id() == organization))
}

/// Use case: a member of the project who may delete its issues changes many
/// at once (E8-4).
///
/// Each issue is moved first and edited after, from what it is at that
/// moment; if it changed meanwhile, it is read and tried once more. An
/// issue refused is left as it was: before moving it, the edit is checked.
/// The one exception: the move and the edit are stored separately, so if
/// what the check saw changes between the two (the sprint is closed, the
/// version released, the assignee loses the right to write, the issue keeps
/// changing or the storage fails), the issue is left moved, not edited, and
/// refused with the reason of what failed.
pub struct ChangeIssues<'a, R, A, W, S, V, E, C, G> {
    issues: &'a R,
    access: &'a A,
    statuses: &'a W,
    sprints: &'a S,
    versions: &'a V,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, W, S, V, E, C, G> ChangeIssues<'a, R, A, W, S, V, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    W: WorkflowStatus,
    S: PlanningSprint,
    V: PlanningVersion,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        issues: &'a R,
        access: &'a A,
        statuses: &'a W,
        sprints: &'a S,
        versions: &'a V,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            issues,
            access,
            statuses,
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
        command: ChangeIssuesCommand,
    ) -> Result<BulkOutcome, BulkError> {
        permission(self.access, actor, organization, project).await?;
        let issues = chosen(command.issues)?;
        let change = command.change;
        if change == IssuesChange::default() {
            return Err(BulkError::NoChange);
        }
        let mut outcome = BulkOutcome::default();
        for issue in issues {
            let mut result = self
                .change(actor, organization, project, issue, &change)
                .await;
            if result.as_ref().is_err_and(BulkFailure::changed_meanwhile) {
                result = self
                    .change(actor, organization, project, issue, &change)
                    .await;
            }
            outcome.add(issue, result)?;
        }
        Ok(outcome)
    }

    /// One try at changing one issue, from what it is now.
    async fn change(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
        change: &IssuesChange,
    ) -> Result<KeyedIssue, BulkFailure> {
        let issue = find_in_project(self.issues, organization, project, issue)
            .await
            .map_err(EditIssueError::from)?
            .ok_or(EditIssueError::IssueNotFound)?;
        let edit = EditIssue::new(
            self.issues,
            self.access,
            self.sprints,
            self.versions,
            self.events,
            self.clock,
            self.ids,
        );
        let Choice::Set(to) = change.status else {
            let command = change.edit_of(&issue);
            return Ok(edit.execute(actor, organization, project, command).await?);
        };
        if change.edits_fields() {
            let command = change.edit_of(&issue);
            edit.check(actor, organization, project, command).await?;
        }
        let moved = TransitionIssue::new(
            self.issues,
            self.access,
            self.statuses,
            self.events,
            self.clock,
            self.ids,
        )
        .execute(
            actor,
            organization,
            project,
            TransitionIssueCommand {
                issue: issue.id(),
                from: issue.status_id(),
                to,
                placement: Placement::Keep,
                neighbour_status: None,
            },
        )
        .await?;
        if !change.edits_fields() {
            return Ok(moved);
        }
        // The move raised the revision: the edit starts from the issue as
        // the move stored it.
        let command = change.edit_of(&moved.issue);
        Ok(edit.execute(actor, organization, project, command).await?)
    }
}

/// Use case: a member of the project who may delete its issues deletes many
/// at once (E8-4). Subtasks are deleted first and epics last, so a parent
/// chosen with all its children is deleted with them. Nothing that was not
/// chosen is deleted: an issue that keeps children is refused.
pub struct DeleteIssues<'a, R, A, P, E, C, G> {
    issues: &'a R,
    access: &'a A,
    rules: &'a P,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, R, A, P, E, C, G> DeleteIssues<'a, R, A, P, E, C, G>
where
    R: IssueRepository,
    A: ProjectAccess + Sync,
    P: ProjectRules,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        issues: &'a R,
        access: &'a A,
        rules: &'a P,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            issues,
            access,
            rules,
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
        issues: Vec<IssueId>,
    ) -> Result<BulkOutcome, BulkError> {
        let key = permission(self.access, actor, organization, project).await?;
        let mut found = Vec::new();
        for (position, id) in chosen(issues)?.into_iter().enumerate() {
            let issue = find_in_project(self.issues, organization, project, id).await?;
            found.push((position, id, issue));
        }
        found.sort_by_key(|(_, _, issue)| issue.as_ref().map(|issue| issue.issue_type().level()));
        let delete = DeleteIssue::new(
            self.issues,
            self.access,
            self.rules,
            self.events,
            self.clock,
            self.ids,
        );
        let mut results = Vec::new();
        for (position, id, issue) in found {
            let result = match issue {
                Some(issue) => delete
                    .execute(actor, organization, project, id, 0)
                    .await
                    .map(|()| KeyedIssue {
                        key: issue.key(&key),
                        issue,
                    }),
                None => Err(DeleteIssueError::IssueNotFound),
            };
            // Stops at once: nothing else is tried with the storage down.
            if let Err(DeleteIssueError::Storage(error)) = result {
                return Err(BulkError::Storage(error));
            }
            results.push((position, id, result.map_err(BulkFailure::Delete)));
        }
        results.sort_by_key(|(position, _, _)| *position);
        let mut outcome = BulkOutcome::default();
        for (_, id, result) in results {
            outcome.add(id, result)?;
        }
        Ok(outcome)
    }
}
