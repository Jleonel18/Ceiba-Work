use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;

use ceiba_kernel::Id;

use crate::application::ports::{CreateProjectOutcome, ProjectRepository, StorageError};
use crate::domain::{
    AccountId, Membership, OrganizationId, Project, ProjectEvent, ProjectId, ProjectKey,
};

/// Hands control to the other tasks once, as a real database call would.
/// Without it two saves "at the same time" would run one after the other
/// and no scenario could catch a race.
async fn yield_now() {
    let mut yielded = false;
    poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

#[derive(Debug, Default)]
struct State {
    projects: Vec<Project>,
    memberships: Vec<Membership>,
    events: Vec<ProjectEvent>,
}

/// Keeps projects, memberships and events in memory instead of a database.
/// Clones share the same storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryProjectRepository {
    state: Arc<Mutex<State>>,
}

impl InMemoryProjectRepository {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// The identifiers of every event stored so far, which the port has no
    /// way to read back.
    pub fn stored_event_ids(&self) -> Vec<Id> {
        self.state().events.iter().map(ProjectEvent::id).collect()
    }

    /// How many projects of the organization are stored.
    pub fn project_count(&self, organization: OrganizationId) -> usize {
        self.state()
            .projects
            .iter()
            .filter(|project| project.organization_id() == organization)
            .count()
    }
}

impl ProjectRepository for InMemoryProjectRepository {
    async fn save_new(
        &self,
        project: &Project,
        admin: &Membership,
        events: &[ProjectEvent],
    ) -> Result<CreateProjectOutcome, StorageError> {
        if admin.project_id() != project.id() {
            return Err(StorageError {
                message: "the membership belongs to another project".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under one lock: atomic, as the port requires.
        let mut state = self.state();
        let taken = state.projects.iter().any(|stored| {
            stored.organization_id() == project.organization_id() && stored.key() == project.key()
        });
        if taken {
            return Ok(CreateProjectOutcome::KeyTaken);
        }
        if state
            .projects
            .iter()
            .any(|stored| stored.id() == project.id())
        {
            return Err(StorageError {
                message: "a project with that identifier is already stored".to_owned(),
            });
        }
        state.projects.push(project.clone());
        state.memberships.push(admin.clone());
        state.events.extend_from_slice(events);
        Ok(CreateProjectOutcome::Saved)
    }

    async fn find_by_id(&self, id: ProjectId) -> Result<Option<Project>, StorageError> {
        yield_now().await;
        let state = self.state();
        Ok(state
            .projects
            .iter()
            .find(|project| project.id() == id)
            .cloned())
    }

    async fn find_by_key(
        &self,
        organization: OrganizationId,
        key: &ProjectKey,
    ) -> Result<Option<Project>, StorageError> {
        yield_now().await;
        let state = self.state();
        Ok(state
            .projects
            .iter()
            .find(|project| project.organization_id() == organization && project.key() == key)
            .cloned())
    }

    async fn find_membership(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<Option<Membership>, StorageError> {
        yield_now().await;
        let state = self.state();
        Ok(state
            .memberships
            .iter()
            .find(|membership| {
                membership.project_id() == project && membership.account_id() == account
            })
            .cloned())
    }

    async fn find_memberships(&self, project: ProjectId) -> Result<Vec<Membership>, StorageError> {
        yield_now().await;
        let state = self.state();
        Ok(state
            .memberships
            .iter()
            .filter(|membership| membership.project_id() == project)
            .cloned()
            .collect())
    }

    async fn find_projects_of_member(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> Result<Vec<(Project, Membership)>, StorageError> {
        yield_now().await;
        let state = self.state();
        Ok(state
            .projects
            .iter()
            .filter(|project| project.organization_id() == organization)
            .filter_map(|project| {
                state
                    .memberships
                    .iter()
                    .find(|membership| {
                        membership.project_id() == project.id()
                            && membership.account_id() == account
                    })
                    .map(|membership| (project.clone(), membership.clone()))
            })
            .collect())
    }
}
