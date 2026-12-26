use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::application::ports::{
    ProjectAccess, ProjectPermission, SearchAction, SearchableIssues, StorageError,
};
use crate::domain::{AccountId, OrganizationId, ProjectId, Searchable};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

type Membership = (AccountId, OrganizationId, ProjectId);

/// Permissions kept in memory for tests. Clones share what they hold.
#[derive(Debug, Clone, Default)]
pub struct InMemoryProjectAccess {
    members: Arc<Mutex<HashMap<Membership, Vec<SearchAction>>>>,
}

impl InMemoryProjectAccess {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes the account a member that may do only these actions; whoever
    /// was never granted anything does not find the project.
    pub fn grant(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        actions: &[SearchAction],
    ) {
        locked(&self.members).insert((actor, organization, project), actions.to_vec());
    }

    /// The account stops being a member.
    pub fn revoke(&self, actor: AccountId, organization: OrganizationId, project: ProjectId) {
        locked(&self.members).remove(&(actor, organization, project));
    }
}

impl ProjectAccess for InMemoryProjectAccess {
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: SearchAction,
    ) -> Result<ProjectPermission, StorageError> {
        Ok(
            match locked(&self.members).get(&(actor, organization, project)) {
                Some(actions) if actions.contains(&action) => ProjectPermission::Allowed,
                Some(_) => ProjectPermission::NotAllowed,
                None => ProjectPermission::NotFound,
            },
        )
    }
}

/// The issues of each project kept in memory for tests. Clones share them.
#[derive(Debug, Clone, Default)]
pub struct InMemorySearchableIssues {
    projects: Arc<Mutex<HashMap<ProjectId, Searchable>>>,
}

impl InMemorySearchableIssues {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces what the project holds.
    pub fn put(&self, project: ProjectId, searchable: Searchable) {
        locked(&self.projects).insert(project, searchable);
    }
}

impl SearchableIssues for InMemorySearchableIssues {
    async fn read(&self, project: ProjectId) -> Result<Searchable, StorageError> {
        Ok(locked(&self.projects)
            .get(&project)
            .cloned()
            .unwrap_or_default())
    }
}
