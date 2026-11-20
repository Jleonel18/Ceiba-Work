//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory workflow repository lives in `ceiba_workflow::testing`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ceiba_kernel::{Clock, Timestamp};
use ceiba_workflow::application::ports::{
    EventPublisher, ProjectAccess, ProjectPermission, Retirement, RetirementId,
    RetirementReservation, StatusRetirement, StorageError, WorkflowAction,
};
use ceiba_workflow::domain::{AccountId, OrganizationId, ProjectId, StatusId, WorkflowEvent};
use ceiba_workflow::testing::InMemoryWorkflowRepository;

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

/// A clock the scenarios set. Clones share the same time.
#[derive(Debug, Clone)]
pub struct FixedClock {
    now: Arc<Mutex<Timestamp>>,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            now: Arc::new(Mutex::new(
                Timestamp::parse_rfc3339("2026-11-19T09:00:00Z").unwrap(),
            )),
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

#[derive(Debug, Default)]
struct Issues {
    /// The statuses that have some issue of their project.
    with_issues: HashSet<(ProjectId, StatusId)>,
    /// Statuses another admin is removing: a reservation of theirs holds.
    reserved_elsewhere: HashSet<(ProjectId, StatusId)>,
    /// The lease the next reservation gets, instead of a minute from now.
    next_until: Option<Timestamp>,
    /// Another change of the workflow is saved right after the next
    /// reservation.
    change_after_reserving: Option<ProjectId>,
    /// Every status the workflow module asked to retire, in order.
    asked: Vec<(ProjectId, StatusId)>,
    granted: Vec<RetirementId>,
    released: Vec<(ProjectId, StatusId, RetirementId)>,
}

/// Answers what the issues module would when asked to retire a status
/// (D41): a status with issues is not reserved, nor one another admin is
/// removing; any other is, for a minute. Counting and marking atomically is
/// that module's business, and its own scenarios check it. Records what it
/// was asked, so the steps can tell whether the reservation was released.
#[derive(Debug)]
pub struct FakeIssues {
    state: Mutex<Issues>,
    clock: FixedClock,
    workflows: InMemoryWorkflowRepository,
}

impl FakeIssues {
    pub fn new(clock: FixedClock, workflows: InMemoryWorkflowRepository) -> Self {
        Self {
            state: Mutex::default(),
            clock,
            workflows,
        }
    }

    pub fn add_issue(&self, project: ProjectId, status: StatusId) {
        self.state
            .lock()
            .unwrap()
            .with_issues
            .insert((project, status));
    }

    pub fn reserved_by_someone_else(&self, project: ProjectId, status: StatusId) {
        self.state
            .lock()
            .unwrap()
            .reserved_elsewhere
            .insert((project, status));
    }

    pub fn grant_next_until(&self, until: Timestamp) {
        self.state.lock().unwrap().next_until = Some(until);
    }

    pub fn change_workflow_after_reserving(&self, project: ProjectId) {
        self.state.lock().unwrap().change_after_reserving = Some(project);
    }

    pub fn asked(&self) -> Vec<(ProjectId, StatusId)> {
        self.state.lock().unwrap().asked.clone()
    }

    pub fn released(&self) -> Vec<(ProjectId, StatusId, RetirementId)> {
        self.state.lock().unwrap().released.clone()
    }

    pub fn granted(&self) -> Vec<RetirementId> {
        self.state.lock().unwrap().granted.clone()
    }
}

impl StatusRetirement for FakeIssues {
    async fn reserve(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<Retirement, StorageError> {
        let mut state = self.state.lock().unwrap();
        state.asked.push((project, status));
        if state.with_issues.contains(&(project, status)) {
            return Ok(Retirement::HasIssues);
        }
        if state.reserved_elsewhere.contains(&(project, status)) {
            return Ok(Retirement::Changed);
        }
        let until = state
            .next_until
            .take()
            .unwrap_or_else(|| self.clock.now().saturating_add(Duration::from_secs(60)));
        let id = RetirementId::new(ceiba_kernel::Id::new_v7(self.clock.now()));
        state.granted.push(id);
        if let Some(changed) = state.change_after_reserving.take() {
            self.workflows.change_meanwhile(changed);
        }
        Ok(Retirement::Reserved(RetirementReservation { id, until }))
    }

    async fn release(
        &self,
        project: ProjectId,
        status: StatusId,
        reservation: RetirementId,
    ) -> Result<(), StorageError> {
        self.state
            .lock()
            .unwrap()
            .released
            .push((project, status, reservation));
        Ok(())
    }
}
