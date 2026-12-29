//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory workflow repository lives in `ceiba_workflow::testing`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use ceiba_kernel::{Clock, Id, Timestamp};
use ceiba_workflow::application::ports::{
    ActiveSprints, EventPublisher, ProjectAccess, ProjectPermission, Retirement, SaveOutcome,
    StatusRetirement, StorageError, WorkflowAction, WorkflowRepository as _,
};
use ceiba_workflow::domain::{
    AccountId, Change, OrganizationId, ProjectId, RetirementMark, StatusId, WorkflowEvent,
};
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

/// Answers what planning would about the active sprints of a project
/// (E5-3), and records whether it was asked.
#[derive(Debug, Default)]
pub struct FakeSprints {
    active: Mutex<HashSet<ProjectId>>,
    asked: Mutex<Vec<ProjectId>>,
}

impl FakeSprints {
    pub fn start(&self, project: ProjectId) {
        self.active.lock().unwrap().insert(project);
    }

    pub fn asked(&self) -> Vec<ProjectId> {
        self.asked.lock().unwrap().clone()
    }
}

impl ActiveSprints for FakeSprints {
    async fn any_active(&self, project: ProjectId) -> Result<bool, StorageError> {
        self.asked.lock().unwrap().push(project);
        Ok(self.active.lock().unwrap().contains(&project))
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

/// Something that happens right after the issues module decides, as if
/// another request or the database did it at that moment.
#[derive(Debug, Clone)]
pub enum AfterRetiring {
    /// The next save of the workflow fails.
    FailNextSave,
    /// Another admin renames a status.
    Rename {
        project: ProjectId,
        status: StatusId,
        to: String,
        actor: AccountId,
    },
}

/// One request of the workflow module to retire a status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub project: ProjectId,
    pub status: StatusId,
    pub mark: RetirementMark,
    /// Whether the stored workflow had the status retiring with that mark
    /// when it was asked.
    pub retiring_when_asked: bool,
}

#[derive(Debug, Default)]
struct Issues {
    /// The statuses that have some issue of their project.
    with_issues: HashSet<(ProjectId, StatusId)>,
    /// The decision kept for each status, with the mark it was taken for.
    decided: HashMap<(ProjectId, StatusId), (RetirementMark, Retirement)>,
    /// Statuses whose next request answers that a later mark was decided.
    superseded: HashSet<(ProjectId, StatusId)>,
    /// Statuses whose next request fails, as a database would.
    failing: HashSet<(ProjectId, StatusId)>,
    after_retiring: Vec<AfterRetiring>,
    /// Every request, in order.
    asked: Vec<Asked>,
}

/// Answers what the issues module would when asked to retire a status for a
/// mark (D42): once per mark, «has issues» or «retired»; the same answer
/// for the same mark; «superseded» for a mark older than the one decided;
/// a «retired» decision never changes. Counting and deciding atomically is
/// that module's business, and its own scenarios check it. Records what it
/// was asked.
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

    /// Its issues were moved to other statuses (E4-3).
    pub fn remove_issues(&self, project: ProjectId, status: StatusId) {
        self.state
            .lock()
            .unwrap()
            .with_issues
            .remove(&(project, status));
    }

    pub fn supersede_next(&self, project: ProjectId, status: StatusId) {
        self.state
            .lock()
            .unwrap()
            .superseded
            .insert((project, status));
    }

    pub fn fail_next(&self, project: ProjectId, status: StatusId) {
        self.state.lock().unwrap().failing.insert((project, status));
    }

    pub fn after_retiring(&self, action: AfterRetiring) {
        self.state.lock().unwrap().after_retiring.push(action);
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.state.lock().unwrap().asked.clone()
    }

    fn decide(&self, project: ProjectId, status: StatusId, mark: RetirementMark) -> Retirement {
        let mut state = self.state.lock().unwrap();
        if state.superseded.remove(&(project, status)) {
            return Retirement::Superseded;
        }
        match state.decided.get(&(project, status)).copied() {
            Some((decided, answer)) if decided == mark => return answer,
            Some((decided, _)) if decided > mark => return Retirement::Superseded,
            Some((_, Retirement::Retired)) => return Retirement::Retired,
            _ => {}
        }
        let answer = if state.with_issues.contains(&(project, status)) {
            Retirement::HasIssues
        } else {
            Retirement::Retired
        };
        state.decided.insert((project, status), (mark, answer));
        answer
    }

    async fn run(&self, action: AfterRetiring) {
        match action {
            AfterRetiring::FailNextSave => self.workflows.fail_next_save("the database is down"),
            AfterRetiring::Rename {
                project,
                status,
                to,
                actor,
            } => {
                let mut workflow = self.workflows.find(project).await.unwrap().unwrap();
                let change = Change {
                    event_id: Id::new_v7(self.clock.now()),
                    actor,
                    now: self.clock.now(),
                };
                let event = workflow.rename_status(status, &to, change).unwrap();
                let saved = self.workflows.save(&workflow, &[event]).await.unwrap();
                assert_eq!(saved, SaveOutcome::Saved);
            }
        }
    }
}

impl StatusRetirement for FakeIssues {
    async fn retire(
        &self,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) -> Result<Retirement, StorageError> {
        let retiring_when_asked = self
            .workflows
            .find(project)
            .await
            .unwrap()
            .and_then(|workflow| workflow.status(status).and_then(|status| status.retiring()))
            == Some(mark);
        let failing = {
            let mut state = self.state.lock().unwrap();
            state.asked.push(Asked {
                project,
                status,
                mark,
                retiring_when_asked,
            });
            state.failing.remove(&(project, status))
        };
        if failing {
            return Err(StorageError {
                message: "the database of issues is down".to_owned(),
            });
        }
        let answer = self.decide(project, status, mark);
        let actions = std::mem::take(&mut self.state.lock().unwrap().after_retiring);
        for action in actions {
            self.run(action).await;
        }
        Ok(answer)
    }
}
