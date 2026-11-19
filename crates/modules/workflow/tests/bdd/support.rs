//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory workflow repository lives in `ceiba_workflow::testing`.

use std::collections::HashMap;
use std::sync::Mutex;

use ceiba_kernel::{Clock, Timestamp};
use ceiba_workflow::application::ports::{
    EventPublisher, ProjectAccess, ProjectPermission, StorageError, WorkflowAction,
};
use ceiba_workflow::domain::{AccountId, OrganizationId, ProjectId, WorkflowEvent};

/// Remembers every published event so the steps can assert on them.
#[derive(Debug, Default)]
pub struct RecordingEventPublisher {
    published: Mutex<Vec<WorkflowEvent>>,
}

impl RecordingEventPublisher {
    pub fn published(&self) -> Vec<WorkflowEvent> {
        self.published.lock().unwrap().clone()
    }
}

impl EventPublisher for RecordingEventPublisher {
    async fn publish(&self, event: WorkflowEvent) -> Result<(), StorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
    }
}

/// A role in a project, as the projects module keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Member,
    ReadOnly,
}

/// Answers what the projects module would with `CheckProjectPermission`:
/// a member of the project may see it, and only its admins may configure
/// it (`ConfigureProject`); anyone else does not find it. The table of
/// permissions is the projects module's business, and its own scenarios
/// check it (E3-3).
#[derive(Debug, Default)]
pub struct FakeProjectAccess {
    roles: Mutex<HashMap<(AccountId, ProjectId), Role>>,
    organizations: Mutex<HashMap<ProjectId, OrganizationId>>,
}

impl FakeProjectAccess {
    pub fn create(&self, project: ProjectId, organization: OrganizationId) {
        self.organizations
            .lock()
            .unwrap()
            .insert(project, organization);
    }

    pub fn grant(&self, account: AccountId, project: ProjectId, role: Role) {
        self.roles.lock().unwrap().insert((account, project), role);
    }
}

impl ProjectAccess for FakeProjectAccess {
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: WorkflowAction,
    ) -> Result<ProjectPermission, StorageError> {
        let in_organization =
            self.organizations.lock().unwrap().get(&project) == Some(&organization);
        let role = self.roles.lock().unwrap().get(&(actor, project)).copied();
        Ok(match (in_organization, role, action) {
            (false, _, _) | (_, None, _) => ProjectPermission::NotFound,
            (true, Some(_), WorkflowAction::View)
            | (true, Some(Role::Admin), WorkflowAction::Configure) => ProjectPermission::Allowed,
            (true, Some(_), WorkflowAction::Configure) => ProjectPermission::NotAllowed,
        })
    }
}

/// A clock the scenarios set.
#[derive(Debug)]
pub struct FixedClock {
    now: Mutex<Timestamp>,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            now: Mutex::new(Timestamp::parse_rfc3339("2026-11-19T09:00:00Z").unwrap()),
        }
    }
}

impl FixedClock {
    pub fn set(&self, now: Timestamp) {
        *self.now.lock().unwrap() = now;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        *self.now.lock().unwrap()
    }
}
