use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ceiba_kernel::Id;

use super::project_log_contract::Recorder;
use crate::application::ports::{ProjectAccess, ProjectLog, ProjectPermission, StorageError};
use crate::domain::{
    AccountId, Activity, Happening, IssueId, OrganizationId, ProjectChange, ProjectId,
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

type Membership = (AccountId, OrganizationId, ProjectId);

/// Permissions kept in memory for tests. Clones share what they hold.
#[derive(Debug, Clone, Default)]
pub struct InMemoryProjectAccess {
    members: Arc<Mutex<HashMap<Membership, ProjectPermission>>>,
}

impl InMemoryProjectAccess {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fixes the answer for an account; whoever has none does not find the
    /// project.
    pub fn answer(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        permission: ProjectPermission,
    ) {
        locked(&self.members).insert((actor, organization, project), permission);
    }
}

impl ProjectAccess for InMemoryProjectAccess {
    async fn may_view(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ProjectPermission, StorageError> {
        Ok(locked(&self.members)
            .get(&(actor, organization, project))
            .copied()
            .unwrap_or(ProjectPermission::NotFound))
    }
}

/// What happened in each project, kept in memory for tests. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct InMemoryProjectLog {
    entries: Arc<Mutex<Vec<(ProjectId, Activity)>>>,
    changes: Arc<Mutex<Vec<(ProjectId, ProjectChange)>>>,
}

impl InMemoryProjectLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes down what happened in a project.
    pub fn put(&self, project: ProjectId, entry: Activity) {
        locked(&self.entries).push((project, entry));
    }

    /// Writes down a change the reports count. It is apart from the
    /// activity: in the databases both are the same event.
    pub fn put_change(&self, project: ProjectId, change: ProjectChange) {
        locked(&self.changes).push((project, change));
    }
}

impl Recorder for InMemoryProjectLog {
    async fn record(&self, project: ProjectId, entry: &Activity) {
        self.put(project, entry.clone());
    }

    async fn record_change(&self, project: ProjectId, change: &ProjectChange) {
        self.put_change(project, change.clone());
    }
}

impl ProjectLog for InMemoryProjectLog {
    async fn activity(
        &self,
        project: ProjectId,
        after: Option<Id>,
        limit: usize,
    ) -> Result<Vec<Activity>, StorageError> {
        let entries = locked(&self.entries);
        let mut entries: Vec<&Activity> = entries
            .iter()
            .filter(|(of, _)| *of == project)
            .map(|(_, entry)| entry)
            .collect();
        entries.sort_by_key(|entry| Reverse((entry.at, entry.id)));
        let deleted: Vec<IssueId> = entries
            .iter()
            .filter(|entry| matches!(entry.what, Happening::IssueDeleted { .. }))
            .filter_map(|entry| entry.what.issue())
            .map(|issue| issue.id)
            .collect();
        // Looked for among all of them: the cursor may be of an issue
        // deleted since.
        let start = match after {
            None => 0,
            Some(after) => match entries.iter().position(|entry| entry.id == after) {
                Some(position) => position + 1,
                None => return Ok(Vec::new()),
            },
        };
        Ok(entries
            .into_iter()
            .skip(start)
            .filter(|entry| {
                matches!(entry.what, Happening::IssueDeleted { .. })
                    || entry
                        .what
                        .issue()
                        .is_none_or(|issue| !deleted.contains(&issue.id))
            })
            .take(limit)
            .cloned()
            .collect())
    }

    async fn changes(&self, project: ProjectId) -> Result<Vec<ProjectChange>, StorageError> {
        let mut changes: Vec<ProjectChange> = locked(&self.changes)
            .iter()
            .filter(|(of, _)| *of == project)
            .map(|(_, change)| change.clone())
            .collect();
        changes.sort_by_key(|change| change.at);
        Ok(changes)
    }
}
