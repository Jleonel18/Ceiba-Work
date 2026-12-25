//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory issue repository lives in `ceiba_issues::testing`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use ceiba_issues::application::ports::{
    DoneStatuses, EventPublisher, InitialStatus, IssueAction, IssueRepository as _, PlanningSprint,
    PlanningVersion, ProjectAccess, ProjectPermission, ProjectRules, ProjectWriters,
    SprintInPlanning, StatusInWorkflow, StorageError, VersionInPlanning, WorkflowStatus,
};
use ceiba_issues::domain::{
    AccountId, IssueEvent, OrganizationId, ProjectId, ProjectKey, RetirementMark, SprintId, Status,
    StatusId, VersionId,
};
use ceiba_issues::testing::InMemoryIssueRepository;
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
    /// Who becomes read-only in a project right after being asked whether
    /// they may write in it: the race of D46.
    demoted_after_asked: HashSet<(AccountId, ProjectId)>,
    /// The projects whose rules keep the subtasks (E2-6).
    keep_subtasks: HashSet<ProjectId>,
}

impl ProjectRules for FakeProjectAccess {
    async fn delete_with_subtasks(&self, project: ProjectId) -> Result<bool, StorageError> {
        Ok(!self.state.lock().unwrap().keep_subtasks.contains(&project))
    }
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
    pub fn keep_subtasks(&self, project: ProjectId) {
        self.state.lock().unwrap().keep_subtasks.insert(project);
    }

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

    pub fn revoke(&self, account: AccountId, project: ProjectId) {
        self.state.lock().unwrap().roles.remove(&(account, project));
    }

    /// The next answer about writing in the project is yes; right after
    /// it, the account only reads it.
    pub fn demote_after_next_question(&self, account: AccountId, project: ProjectId) {
        self.state
            .lock()
            .unwrap()
            .demoted_after_asked
            .insert((account, project));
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
        let mut state = self.state.lock().unwrap();
        let Some((owner, key)) = state.projects.get(&project) else {
            return Ok(ProjectPermission::NotFound);
        };
        let role = state.roles.get(&(actor, project));
        let answer = match (role, action) {
            _ if *owner != organization => ProjectPermission::NotFound,
            (None, _) => ProjectPermission::NotFound,
            _ if state.expelled.contains(&actor) => ProjectPermission::NotAllowed,
            // `WriteIssues` and `DeleteIssues` go to the same roles (D26).
            (Some(Role::Admin | Role::Member), IssueAction::Write | IssueAction::Delete) => {
                ProjectPermission::Allowed { key: key.clone() }
            }
            (Some(Role::ReadOnly), IssueAction::Write | IssueAction::Delete) => {
                ProjectPermission::NotAllowed
            }
            (Some(_), IssueAction::View) => ProjectPermission::Allowed { key: key.clone() },
        };
        if action != IssueAction::View && state.demoted_after_asked.remove(&(actor, project)) {
            state.roles.insert((actor, project), Role::ReadOnly);
        }
        Ok(answer)
    }
}

/// The source of the copy of the writers (D46), with the same table as
/// [`ProjectAccess`]: in the organization of the project, whether the
/// account may write in it.
impl ProjectWriters for FakeProjectAccess {
    async fn may_write(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<bool, StorageError> {
        let organization = self
            .state
            .lock()
            .unwrap()
            .projects
            .get(&project)
            .map(|(organization, _)| *organization);
        let Some(organization) = organization else {
            return Ok(false);
        };
        Ok(matches!(
            self.permission(account, organization, project, IssueAction::Write)
                .await?,
            ProjectPermission::Allowed { .. }
        ))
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
#[derive(Debug)]
pub struct FakeWorkflows {
    workflows: Mutex<HashMap<ProjectId, Vec<(Status, Group)>>>,
    /// The clock of the scenario, so a read of the workflow can take time.
    clock: FixedClock,
    /// When set, the next read of the workflow answers at this instant: the
    /// clock jumps to it while the read is under way.
    answers_at: Mutex<Option<Timestamp>>,
    /// When set, the status is retired while the next read is under way.
    retire_during_read:
        Mutex<Option<(InMemoryIssueRepository, ProjectId, StatusId, RetirementMark)>>,
    /// The statuses the workflow module marked as retiring (D42).
    retiring: Mutex<HashSet<(ProjectId, StatusId)>>,
}

impl FakeWorkflows {
    pub fn new(clock: FixedClock) -> Self {
        Self {
            workflows: Mutex::default(),
            clock,
            answers_at: Mutex::default(),
            retire_during_read: Mutex::default(),
            retiring: Mutex::default(),
        }
    }

    /// The workflow module marks the status as retiring (D42): no read
    /// offers it to new issues any more.
    pub fn mark_retiring(&self, project: ProjectId, status: StatusId) {
        self.retiring.lock().unwrap().insert((project, status));
    }

    /// While the next read of the workflow is under way, the workflow module
    /// marks the status and the issues module retires it (D42): the read
    /// still offers the status.
    pub fn retire_during_next_read(
        &self,
        issues: InMemoryIssueRepository,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) {
        *self.retire_during_read.lock().unwrap() = Some((issues, project, status, mark));
    }

    /// The status becomes the first of the to-do group, as if the statuses
    /// before it were removed.
    pub fn make_initial(&self, project: ProjectId, name: &str) {
        let mut workflows = self.workflows.lock().unwrap();
        let statuses = workflows.get_mut(&project).expect("a prepared workflow");
        let index = statuses
            .iter()
            .position(|(status, _)| status.name == name)
            .unwrap_or_else(|| panic!("no status {name:?}"));
        let (status, _) = statuses.remove(index);
        statuses.insert(0, (status, Group::ToDo));
    }

    /// Drops the effects scheduled for the next read when no read met them.
    pub fn forget_read_effects(&self) {
        self.retire_during_read.lock().unwrap().take();
        self.answers_at.lock().unwrap().take();
    }

    /// The next read of the workflow takes until `instant`.
    pub fn answer_next_read_at(&self, instant: Timestamp) {
        *self.answers_at.lock().unwrap() = Some(instant);
    }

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

    /// The name of the status of the project with that identifier.
    pub fn name_of(&self, project: ProjectId, status: StatusId) -> Option<String> {
        self.workflows
            .lock()
            .unwrap()
            .get(&project)?
            .iter()
            .find(|(candidate, _)| candidate.id == status)
            .map(|(candidate, _)| candidate.name.clone())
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
        let answer = self.read(project);
        let retiring = self.retire_during_read.lock().unwrap().take();
        if let Some((issues, project, status, mark)) = retiring {
            issues.retire(project, status, mark).await.unwrap();
        }
        if let Some(instant) = self.answers_at.lock().unwrap().take() {
            self.clock.set(instant);
        }
        Ok(answer)
    }
}

/// What the query of the workflow module answers about a status of a
/// project (D47).
impl WorkflowStatus for FakeWorkflows {
    async fn find(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> Result<StatusInWorkflow, StorageError> {
        let found = self
            .workflows
            .lock()
            .unwrap()
            .get(&project)
            .and_then(|statuses| {
                statuses
                    .iter()
                    .find(|(candidate, _)| candidate.id == status)
                    .map(|(candidate, _)| candidate.clone())
            });
        let retiring = self.retiring.lock().unwrap().contains(&(project, status));
        Ok(match found {
            Some(status) if retiring => StatusInWorkflow::Retiring(status),
            Some(status) => StatusInWorkflow::Offered(status),
            None => StatusInWorkflow::Missing,
        })
    }
}

impl FakeWorkflows {
    fn read(&self, project: ProjectId) -> Option<Status> {
        self.workflows
            .lock()
            .unwrap()
            .get(&project)
            .map(|statuses| {
                let retiring = self.retiring.lock().unwrap();
                statuses
                    .iter()
                    .find(|(status, group)| {
                        *group == Group::ToDo && !retiring.contains(&(project, status.id))
                    })
                    .map(|(status, _)| status.clone())
                    .expect("a workflow always has a to-do status")
            })
    }
}

/// A status with a new identifier.
pub fn status(ids: &QueuedIdGenerator, name: &str) -> Status {
    Status {
        id: StatusId::new(ids.fresh()),
        name: name.to_owned(),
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

/// Projects answering no about writing, whoever asks: to make the copy of
/// the writers know that someone may not write (D46).
pub struct AnswersNo;

impl ProjectWriters for AnswersNo {
    async fn may_write(
        &self,
        _project: ProjectId,
        _account: AccountId,
    ) -> Result<bool, StorageError> {
        Ok(false)
    }
}

/// The sprints of the planning module (D55): each one belongs to a project
/// and is open (planned or active) until it is closed. Planning's own
/// scenarios check how a sprint gets there (E6-1, E6-2, E6-3).
#[derive(Debug, Default)]
pub struct FakeSprints {
    /// The project of each sprint, and whether it is closed.
    sprints: Mutex<HashMap<SprintId, (ProjectId, bool)>>,
}

impl FakeSprints {
    pub fn add(&self, sprint: SprintId, project: ProjectId) {
        self.sprints
            .lock()
            .unwrap()
            .insert(sprint, (project, false));
    }

    pub fn close(&self, sprint: SprintId) {
        if let Some((_, closed)) = self.sprints.lock().unwrap().get_mut(&sprint) {
            *closed = true;
        }
    }
}

impl PlanningSprint for FakeSprints {
    async fn find(
        &self,
        project: ProjectId,
        sprint: SprintId,
    ) -> Result<SprintInPlanning, StorageError> {
        Ok(match self.sprints.lock().unwrap().get(&sprint) {
            Some((owner, _)) if *owner != project => SprintInPlanning::Missing,
            Some((_, true)) => SprintInPlanning::Closed,
            Some((_, false)) => SprintInPlanning::Open,
            None => SprintInPlanning::Missing,
        })
    }
}

/// The versions of the planning module, as it answers issues (E7-1, D84).
#[derive(Debug, Default)]
pub struct FakeVersions {
    /// The project of each version, and whether it is released.
    versions: Mutex<HashMap<VersionId, (ProjectId, bool)>>,
}

impl FakeVersions {
    pub fn add(&self, version: VersionId, project: ProjectId) {
        self.versions
            .lock()
            .unwrap()
            .insert(version, (project, false));
    }

    pub fn release(&self, version: VersionId) {
        if let Some((_, released)) = self.versions.lock().unwrap().get_mut(&version) {
            *released = true;
        }
    }
}

impl PlanningVersion for FakeVersions {
    async fn find(
        &self,
        project: ProjectId,
        version: VersionId,
    ) -> Result<VersionInPlanning, StorageError> {
        Ok(match self.versions.lock().unwrap().get(&version) {
            Some((owner, released)) if *owner == project => {
                if *released {
                    VersionInPlanning::Released
                } else {
                    VersionInPlanning::Open
                }
            }
            _ => VersionInPlanning::Missing,
        })
    }
}

/// The statuses of the done group, as the workflow module answers them
/// (E6-3, D56).
impl DoneStatuses for FakeWorkflows {
    async fn of(&self, project: ProjectId) -> Result<Vec<StatusId>, StorageError> {
        Ok(self
            .workflows
            .lock()
            .unwrap()
            .get(&project)
            .map(|statuses| {
                statuses
                    .iter()
                    .filter(|(_, group)| *group == Group::Done)
                    .map(|(status, _)| status.id)
                    .collect()
            })
            .unwrap_or_default())
    }
}
