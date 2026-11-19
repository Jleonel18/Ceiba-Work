//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory issue repository lives in `ceiba_issues::testing`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

use ceiba_issues::application::ports::{
    EventPublisher, InitialStatus, IssueAction, ProjectAccess, ProjectPermission, StorageError,
};
use ceiba_issues::domain::{
    AccountId, IssueEvent, OrganizationId, ProjectId, ProjectKey, Status, StatusId,
};
use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};

/// Remembers every published event so the steps can assert on them.
#[derive(Debug, Default)]
pub struct RecordingEventPublisher {
    published: Mutex<Vec<IssueEvent>>,
}

impl RecordingEventPublisher {
    pub fn published(&self) -> Vec<IssueEvent> {
        self.published.lock().unwrap().clone()
    }
}

impl EventPublisher for RecordingEventPublisher {
    async fn publish(&self, event: IssueEvent) -> Result<(), StorageError> {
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

#[derive(Debug, Default)]
struct Projects {
    /// The organization and the key of each project.
    projects: HashMap<ProjectId, (OrganizationId, ProjectKey)>,
    roles: HashMap<(AccountId, ProjectId), Role>,
    /// Accounts that may no longer work in the organization.
    expelled: HashSet<AccountId>,
}

/// Answers what the projects module would with `CheckProjectPermission`:
/// the admins and members of the project may write in it
/// (`WriteIssues`), not who only reads it nor who was expelled from the
/// organization; anyone else does not find it. The table of permissions is
/// the projects module's business, and its own scenarios check it (E3-3).
#[derive(Debug, Default)]
pub struct FakeProjectAccess {
    state: Mutex<Projects>,
}

impl FakeProjectAccess {
    pub fn create(&self, project: ProjectId, organization: OrganizationId, key: &str) {
        self.state
            .lock()
            .unwrap()
            .projects
            .insert(project, (organization, ProjectKey::new(key)));
    }

    pub fn grant(&self, account: AccountId, project: ProjectId, role: Role) {
        self.state
            .lock()
            .unwrap()
            .roles
            .insert((account, project), role);
    }

    pub fn expel(&self, account: AccountId) {
        self.state.lock().unwrap().expelled.insert(account);
    }
}

impl ProjectAccess for FakeProjectAccess {
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: IssueAction,
    ) -> Result<ProjectPermission, StorageError> {
        let state = self.state.lock().unwrap();
        let Some((owner, key)) = state.projects.get(&project) else {
            return Ok(ProjectPermission::NotFound);
        };
        let role = state.roles.get(&(actor, project));
        Ok(match (role, action) {
            _ if *owner != organization => ProjectPermission::NotFound,
            (None, _) => ProjectPermission::NotFound,
            _ if state.expelled.contains(&actor) => ProjectPermission::NotAllowed,
            (Some(Role::Admin | Role::Member), IssueAction::Write) => {
                ProjectPermission::Allowed { key: key.clone() }
            }
            (Some(Role::ReadOnly), IssueAction::Write) => ProjectPermission::NotAllowed,
        })
    }
}

/// A group of statuses of the workflow module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    ToDo,
    InProgress,
    Done,
}

/// The workflows of the projects as the workflow module would keep them:
/// statuses in order, each with its group. Answers the first status of the
/// to-do group, as the query of that module does; its rules are that
/// module's business, and its own scenarios check them (E5-1).
#[derive(Debug, Default)]
pub struct FakeWorkflows {
    workflows: Mutex<HashMap<ProjectId, Vec<(Status, Group)>>>,
}

impl FakeWorkflows {
    pub fn prepare(&self, project: ProjectId, statuses: Vec<(Status, Group)>) {
        self.workflows.lock().unwrap().insert(project, statuses);
    }

    pub fn add(&self, project: ProjectId, status: Status, group: Group) {
        self.workflows
            .lock()
            .unwrap()
            .get_mut(&project)
            .expect("a prepared workflow")
            .push((status, group));
    }

    /// The identifier of the status of the project with that name.
    pub fn status_named(&self, project: ProjectId, name: &str) -> Option<StatusId> {
        self.workflows
            .lock()
            .unwrap()
            .get(&project)?
            .iter()
            .find(|(status, _)| status.name == name)
            .map(|(status, _)| status.id)
    }

    /// Puts the statuses in the order of the names.
    pub fn reorder(&self, project: ProjectId, names: &[String]) {
        let mut workflows = self.workflows.lock().unwrap();
        let statuses = workflows.get_mut(&project).expect("a prepared workflow");
        assert_eq!(statuses.len(), names.len(), "every status, once");
        statuses.sort_by_key(|(status, _)| {
            names
                .iter()
                .position(|name| *name == status.name)
                .unwrap_or_else(|| panic!("{:?} is not in the order", status.name))
        });
    }
}

impl InitialStatus for FakeWorkflows {
    async fn of(&self, project: ProjectId) -> Result<Option<Status>, StorageError> {
        Ok(self
            .workflows
            .lock()
            .unwrap()
            .get(&project)
            .map(|statuses| {
                statuses
                    .iter()
                    .find(|(_, group)| *group == Group::ToDo)
                    .map(|(status, _)| status.clone())
                    .expect("a workflow always has a to-do status")
            }))
    }
}

/// A status with a new identifier.
pub fn status(ids: &QueuedIdGenerator, name: &str) -> Status {
    Status {
        id: StatusId::new(ids.fresh()),
        name: name.to_owned(),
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

/// Hands out the identifiers the scenario queued, in order. With none
/// queued it makes a new one, different every time.
#[derive(Debug, Default)]
pub struct QueuedIdGenerator {
    queued: Mutex<VecDeque<Id>>,
}

impl QueuedIdGenerator {
    pub fn queue(&self, id: Id) {
        self.queued.lock().unwrap().push_back(id);
    }

    /// A new identifier that does not take one of the queue: for what the
    /// scenario sets up itself.
    pub fn fresh(&self) -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }
}

impl IdGenerator for QueuedIdGenerator {
    fn generate(&self) -> Id {
        let queued = self.queued.lock().unwrap().pop_front();
        queued.unwrap_or_else(|| self.fresh())
    }
}
