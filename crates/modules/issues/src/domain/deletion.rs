//! Deleting an issue (E4-8, D48).
//!
//! The deletion is logical: the issue keeps its row and its number, and is
//! no longer seen. Whether it may be deleted (it is still seen, and no issue
//! that is seen has it as parent) is decided by the repository in the
//! transaction that stores the deletion, which is the only place where
//! every issue of the project is in view.

use super::events::IssueEvent;
use super::issue::{Creation, Issue, IssueId};
use super::references::ProjectId;

/// A deletion of an issue, planned from the issue as it was read, with the
/// `IssueDeleted` event to store with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueDeletion {
    issue_id: IssueId,
    project_id: ProjectId,
    event: IssueEvent,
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
}
