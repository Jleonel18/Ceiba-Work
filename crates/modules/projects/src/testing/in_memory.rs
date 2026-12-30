use std::collections::{HashMap, HashSet};
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::Poll;

use ceiba_kernel::Id;

use crate::application::ports::{
    CreateProjectOutcome, DeleteProjectOutcome, ProjectRepository, SaveCodeOutcome,
    SaveDetailsOutcome, SaveMembersOutcome, StorageError,
};
use crate::domain::{
    AccountId, Membership, MembershipChange, OrganizationId, OrganizationStanding, Project,
    ProjectCode, ProjectEvent, ProjectId, ProjectKey, Role, keeps_an_admin,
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
    /// Every key each project has or had (E2-4), in its organization.
    keys: HashMap<(OrganizationId, ProjectKey), ProjectId>,
    memberships: Vec<Membership>,
    events: Vec<ProjectEvent>,
    /// This module's copy of who may work in each organization (D25).
    standings: HashMap<(OrganizationId, AccountId), OrganizationStanding>,
    /// Who an admin removed from each project, so its code does not let
    /// them in again (E3-5).
    removed_by_admin: HashSet<(ProjectId, AccountId)>,
}

impl State {
    /// Whether another project than `project` has its code.
    fn code_taken(&self, project: &Project) -> bool {
        self.projects
            .iter()
            .any(|stored| stored.id() != project.id() && stored.code().matches(project.code()))
    }

    /// Whether `membership` counts under the stored copy of its account's
    /// standing in `organization`.
    fn counts(&self, organization: OrganizationId, membership: &Membership) -> bool {
        self.standings
            .get(&(organization, membership.account_id()))
            .is_some_and(|standing| membership.is_valid_under(standing))
    }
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

    /// Every event stored so far, in order.
    pub fn stored_events(&self) -> Vec<ProjectEvent> {
        self.state().events.clone()
    }

    /// Stores `standing` at once, as [`ProjectRepository::save_standing`]
    /// would: only if it is newer than the stored one. For tests that need
    /// the copy to change at an exact moment, between two calls of a use
    /// case.
    pub fn put_standing(&self, standing: OrganizationStanding) {
        let mut state = self.state();
        let key = (standing.organization_id(), standing.account_id());
        let newer = state
            .standings
            .get(&key)
            .is_none_or(|stored| standing.supersedes(stored));
        if newer {
            state.standings.insert(key, standing);
        }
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
        // A project is never born without an admin (E3-3).
        if admin.role() != Role::Admin {
            return Err(StorageError {
                message: "the creator of a project must be its admin".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under one lock: atomic, as the port requires.
        let mut state = self.state();
        let key = (project.organization_id(), project.key().clone());
        if state.keys.contains_key(&key) {
            return Ok(CreateProjectOutcome::KeyTaken);
        }
        if state.code_taken(project) {
            return Ok(CreateProjectOutcome::CodeTaken);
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
        let counts = state
            .standings
            .get(&(project.organization_id(), admin.account_id()))
            .is_some_and(|standing| admin.is_valid_under(standing));
        if !counts {
            return Ok(CreateProjectOutcome::NotInOrganization);
        }
        state.keys.insert(key, project.id());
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
        let found = state.keys.get(&(organization, key.clone()));
        Ok(state
            .projects
            .iter()
            .find(|project| Some(&project.id()) == found)
            .cloned())
    }

    async fn find_by_code(&self, code: &ProjectCode) -> Result<Option<Project>, StorageError> {
        yield_now().await;
        let state = self.state();
        Ok(state
            .projects
            .iter()
            .find(|project| project.code().matches(code))
            .cloned())
    }

    async fn was_removed_by_admin(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<bool, StorageError> {
        yield_now().await;
        Ok(self.state().removed_by_admin.contains(&(project, account)))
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

    async fn find_projects_of_organization(
        &self,
        organization: OrganizationId,
    ) -> Result<Vec<(Project, Vec<Membership>)>, StorageError> {
        yield_now().await;
        let state = self.state();
        Ok(state
            .projects
            .iter()
            .filter(|project| project.organization_id() == organization)
            .map(|project| {
                let members = state
                    .memberships
                    .iter()
                    .filter(|membership| membership.project_id() == project.id())
                    .cloned()
                    .collect();
                (project.clone(), members)
            })
            .collect())
    }

    async fn save_members(
        &self,
        project: &Project,
        changes: &[MembershipChange],
        events: &[ProjectEvent],
        authority: Option<&Membership>,
    ) -> Result<SaveMembersOutcome, StorageError> {
        if changes
            .iter()
            .map(MembershipChange::membership)
            .chain(authority)
            .any(|membership| membership.project_id() != project.id())
        {
            return Err(StorageError {
                message: "a membership belongs to another project".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under one lock: atomic, as the port requires.
        let mut state = self.state();
        let Some(index) = state
            .projects
            .iter()
            .position(|stored| stored.id() == project.id())
        else {
            return Ok(SaveMembersOutcome::Stale);
        };
        let stored = &state.projects[index];
        if stored.members_revision().checked_add(1) != Some(project.members_revision()) {
            return Ok(SaveMembersOutcome::Stale);
        }
        let organization = stored.organization_id();
        // The actor's membership, then each change, is checked against this
        // module's copy of the organization, under the same lock (D25).
        if let Some(authority) = authority {
            let counts = state
                .standings
                .get(&(organization, authority.account_id()))
                .is_some_and(|standing| authority.is_valid_under(standing));
            if !counts {
                return Ok(SaveMembersOutcome::AuthorityLost);
            }
        }
        // Never leave the project without an admin who counts (D25).
        let current: Vec<Membership> = state
            .memberships
            .iter()
            .filter(|membership| membership.project_id() == project.id())
            .cloned()
            .collect();
        let counts = |membership: &Membership| {
            state
                .standings
                .get(&(organization, membership.account_id()))
                .is_some_and(|standing| membership.is_valid_under(standing))
        };
        if !keeps_an_admin(&current, changes, counts) {
            return Ok(SaveMembersOutcome::LastAdmin);
        }
        for change in changes {
            let membership = change.membership();
            let standing = state
                .standings
                .get(&(organization, membership.account_id()))
                .copied()
                .unwrap_or_else(|| {
                    OrganizationStanding::outsider(organization, membership.account_id())
                });
            match change {
                MembershipChange::Added(_) if !standing.may_work() => {
                    return Ok(SaveMembersOutcome::NotInOrganization);
                }
                MembershipChange::Added(_) if !membership.is_valid_under(&standing) => {
                    return Ok(SaveMembersOutcome::Stale);
                }
                MembershipChange::Revoked(_) if membership.is_valid_under(&standing) => {
                    return Ok(SaveMembersOutcome::StillValid);
                }
                // Expelled, or readmitted, after the decision: it has to be
                // added again, never given a role (D25).
                MembershipChange::RoleChanged(_) if !membership.is_valid_under(&standing) => {
                    return Ok(SaveMembersOutcome::Stale);
                }
                _ => {}
            }
        }
        let stored = &state.projects[index];
        // Only the members revision and the update instant of the project.
        state.projects[index] = Project::restore(
            stored.id(),
            stored.organization_id(),
            stored.key().clone(),
            stored.name().clone(),
            stored.description().cloned(),
            stored.template(),
            stored.rules(),
            stored.code().clone(),
            stored.revision(),
            project.members_revision(),
            stored.created_at(),
            project.updated_at(),
        );
        for change in changes {
            let membership = change.membership();
            let same = |stored: &Membership| {
                stored.project_id() == membership.project_id()
                    && stored.account_id() == membership.account_id()
            };
            state.memberships.retain(|stored| !same(stored));
            if matches!(
                change,
                MembershipChange::Added(_) | MembershipChange::RoleChanged(_)
            ) {
                state.memberships.push(membership.clone());
            }
            let removal = (membership.project_id(), membership.account_id());
            match change {
                MembershipChange::RemovedByAdmin(_) => {
                    state.removed_by_admin.insert(removal);
                }
                MembershipChange::Added(_) => {
                    state.removed_by_admin.remove(&removal);
                }
                _ => {}
            }
        }
        state.events.extend_from_slice(events);
        Ok(SaveMembersOutcome::Saved)
    }

    async fn save_code(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> Result<SaveCodeOutcome, StorageError> {
        if authority.project_id() != project.id() {
            return Err(StorageError {
                message: "the membership belongs to another project".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under one lock: atomic, as the port requires.
        let mut state = self.state();
        let Some(index) = state
            .projects
            .iter()
            .position(|stored| stored.id() == project.id())
        else {
            return Ok(SaveCodeOutcome::Stale);
        };
        let stored = &state.projects[index];
        if stored.members_revision().checked_add(1) != Some(project.members_revision()) {
            return Ok(SaveCodeOutcome::Stale);
        }
        if !state.counts(stored.organization_id(), authority) {
            return Ok(SaveCodeOutcome::AuthorityLost);
        }
        if state.code_taken(project) {
            return Ok(SaveCodeOutcome::CodeTaken);
        }
        let stored = &state.projects[index];
        // Only the code, the members revision and the update instant.
        state.projects[index] = Project::restore(
            stored.id(),
            stored.organization_id(),
            stored.key().clone(),
            stored.name().clone(),
            stored.description().cloned(),
            stored.template(),
            stored.rules(),
            project.code().clone(),
            stored.revision(),
            project.members_revision(),
            stored.created_at(),
            project.updated_at(),
        );
        state.events.extend_from_slice(events);
        Ok(SaveCodeOutcome::Saved)
    }

    async fn save_details(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> Result<SaveDetailsOutcome, StorageError> {
        if authority.project_id() != project.id() {
            return Err(StorageError {
                message: "the membership belongs to another project".to_owned(),
            });
        }
        yield_now().await;
        // Check and save under one lock: atomic, as the port requires.
        let mut state = self.state();
        let Some(index) = state.projects.iter().position(|stored| {
            stored.id() == project.id()
                && stored.revision().checked_add(1) == Some(project.revision())
                && stored.members_revision() == project.members_revision()
        }) else {
            return Ok(SaveDetailsOutcome::Stale);
        };
        if !state.counts(project.organization_id(), authority) {
            return Ok(SaveDetailsOutcome::AuthorityLost);
        }
        let key = (project.organization_id(), project.key().clone());
        if state
            .keys
            .get(&key)
            .is_some_and(|owner| *owner != project.id())
        {
            return Ok(SaveDetailsOutcome::KeyTaken);
        }
        state.keys.insert(key, project.id());
        let stored = &state.projects[index];
        // Only the details, the rules, the revision and the update instant.
        state.projects[index] = Project::restore(
            stored.id(),
            stored.organization_id(),
            project.key().clone(),
            project.name().clone(),
            project.description().cloned(),
            stored.template(),
            project.rules(),
            stored.code().clone(),
            project.revision(),
            stored.members_revision(),
            stored.created_at(),
            project.updated_at(),
        );
        state.events.extend_from_slice(events);
        Ok(SaveDetailsOutcome::Saved)
    }

    async fn delete(
        &self,
        project: &Project,
        event: &ProjectEvent,
        authority: &Membership,
    ) -> Result<DeleteProjectOutcome, StorageError> {
        if authority.project_id() != project.id() {
            return Err(StorageError {
                message: "the membership belongs to another project".to_owned(),
            });
        }
        yield_now().await;
        // Check and delete under one lock: atomic, as the port requires.
        let mut state = self.state();
        let Some(index) = state.projects.iter().position(|stored| {
            stored.id() == project.id()
                && stored.revision() == project.revision()
                && stored.members_revision() == project.members_revision()
        }) else {
            return Ok(DeleteProjectOutcome::Stale);
        };
        if !state.counts(project.organization_id(), authority) {
            return Ok(DeleteProjectOutcome::AuthorityLost);
        }
        let id = project.id();
        state.projects.remove(index);
        state.keys.retain(|_, owner| *owner != id);
        state
            .memberships
            .retain(|membership| membership.project_id() != id);
        state.removed_by_admin.retain(|(owner, _)| *owner != id);
        state.events.push(event.clone());
        Ok(DeleteProjectOutcome::Deleted)
    }

    async fn save_standing(&self, standing: &OrganizationStanding) -> Result<(), StorageError> {
        yield_now().await;
        // Check and save under one lock: atomic, as the port requires.
        let mut state = self.state();
        let key = (standing.organization_id(), standing.account_id());
        let newer = state
            .standings
            .get(&key)
            .is_none_or(|stored| standing.supersedes(stored));
        if newer {
            state.standings.insert(key, *standing);
        }
        Ok(())
    }

    async fn find_standing(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> Result<Option<OrganizationStanding>, StorageError> {
        yield_now().await;
        Ok(self
            .state()
            .standings
            .get(&(organization, account))
            .copied())
    }
}
