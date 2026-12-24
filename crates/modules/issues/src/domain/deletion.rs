//! Deleting an issue (E4-8, D48).
//!
//! The deletion is logical: the issue keeps its row and its number, and is
//! no longer seen. Whether it may be deleted (it is still seen, and no issue
//! that is seen has it as parent) is decided by the repository in the
//! transaction that stores the deletion, which is the only place where
//! every issue of the project is in view.

use ceiba_kernel::Id;

use super::events::IssueEvent;
use super::issue::{Creation, Issue, IssueId, IssueType};
use super::references::ProjectId;

/// A deletion of an issue, planned from the issue as it was read, with the
/// `IssueDeleted` event to store with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueDeletion {
    issue_id: IssueId,
    project_id: ProjectId,
    event: IssueEvent,
    /// Its subtasks, deleted with it, each with its own event (E2-6).
    subtasks: Vec<(IssueId, IssueEvent)>,
}

impl Issue {
    /// Plans deleting the issue (D48). It does not compare the revision:
    /// if the issue is still seen when it is stored, it is deleted.
    pub fn delete(&self, creation: Creation) -> IssueDeletion {
        IssueDeletion {
            issue_id: self.id(),
            project_id: self.project_id(),
            event: IssueEvent::IssueDeleted {
                event_id: creation.event_id,
                organization_id: self.organization_id(),
                project_id: self.project_id(),
                issue_id: self.id(),
                number: self.number(),
                title: self.title().clone(),
                account_id: creation.actor,
                occurred_at: creation.now,
            },
            subtasks: Vec::new(),
        }
    }

    /// Whether `other` is a subtask of this issue. What an epic has under
    /// it are not subtasks: they are work of their own (D48, D86).
    pub fn has_subtask(&self, other: &Issue) -> bool {
        other.parent_id() == Some(self.id()) && other.issue_type() == IssueType::Subtask
    }

    /// Plans deleting the issue with those of `issues` that are its
    /// subtasks (E2-6, D86), all of them by the same person at the same
    /// time. `ids` gives an identifier for the event of each one.
    pub fn delete_with_subtasks(
        &self,
        issues: &[Issue],
        creation: Creation,
        mut ids: impl FnMut() -> Id,
    ) -> IssueDeletion {
        let subtasks = issues
            .iter()
            .filter(|issue| self.has_subtask(issue))
            .map(|subtask| {
                let deletion = subtask.delete(Creation {
                    event_id: ids(),
                    actor: creation.actor,
                    now: creation.now,
                });
                (deletion.issue_id, deletion.event)
            })
            .collect();
        IssueDeletion {
            subtasks,
            ..self.delete(creation)
        }
    }
}

impl IssueDeletion {
    pub fn issue_id(&self) -> IssueId {
        self.issue_id
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    /// When it was deleted: the `deleted_at` the repository stores.
    pub fn occurred_at(&self) -> ceiba_kernel::Timestamp {
        self.event.occurred_at()
    }

    /// The `IssueDeleted` event to store with the deletion.
    pub fn event(&self) -> &IssueEvent {
        &self.event
    }

    /// The subtasks to delete with it, with the `IssueDeleted` of each one.
    pub fn subtasks(&self) -> &[(IssueId, IssueEvent)] {
        &self.subtasks
    }

    /// What is deleted when the issue has these children now, as the store
    /// reads them: itself and each of them, with their events. `None` when
    /// one of them is not planned: nothing may be deleted then. One planned
    /// that is no longer among them stays as it is.
    pub fn with_children(&self, children: &[IssueId]) -> Option<Vec<(IssueId, IssueEvent)>> {
        let mut deleted = vec![(self.issue_id, self.event.clone())];
        for child in children {
            let planned = self.subtasks.iter().find(|(id, _)| id == child)?;
            deleted.push(planned.clone());
        }
        Some(deleted)
    }
}
