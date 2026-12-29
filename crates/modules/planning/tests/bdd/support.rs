use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use ceiba_kernel::{Clock, IdGenerator, Timestamp, UuidV7Generator};
use ceiba_planning::application::ports::{
    PlanningAction, ProjectAccess, ProjectPermission, SprintRepository as _, StorageError,
};
use ceiba_planning::domain::{AccountId, OrganizationId, ProjectId, Sprint, SprintEvent, SprintId};
use ceiba_planning::testing::InMemorySprintRepository;

use crate::rules::RulesState;
use crate::versions::VersionsState;
use cucumber::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Member,
    ReadOnly,
}

#[derive(Debug, Default)]
struct Projects {
    organizations: HashMap<ProjectId, OrganizationId>,
    roles: HashMap<(AccountId, ProjectId), Role>,
    expelled: HashSet<AccountId>,
}

#[derive(Debug, Default)]
pub struct FakeProjectAccess {
    projects: Mutex<Projects>,
}

impl FakeProjectAccess {
    pub fn create(&self, project: ProjectId, organization: OrganizationId) {
        self.projects
            .lock()
            .unwrap()
            .organizations
            .insert(project, organization);
    }

    pub fn grant(&self, account: AccountId, project: ProjectId, role: Role) {
        self.projects
            .lock()
            .unwrap()
            .roles
            .insert((account, project), role);
    }

    pub fn expel(&self, account: AccountId) {
        self.projects.lock().unwrap().expelled.insert(account);
    }
}

impl ProjectAccess for FakeProjectAccess {
    async fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: PlanningAction,
    ) -> Result<ProjectPermission, StorageError> {
        let projects = self.projects.lock().unwrap();
        let Some(owner) = projects.organizations.get(&project) else {
            return Ok(ProjectPermission::NotFound);
        };
        if *owner != organization {
            return Ok(ProjectPermission::NotFound);
        }
        let Some(role) = projects.roles.get(&(actor, project)) else {
            return Ok(ProjectPermission::NotFound);
        };
        if projects.expelled.contains(&actor) {
            return Ok(ProjectPermission::NotAllowed);
        }
        Ok(match (role, action) {
            (Role::Admin | Role::Member, PlanningAction::Manage | PlanningAction::View)
            | (Role::ReadOnly, PlanningAction::View) => ProjectPermission::Allowed,
            (Role::ReadOnly, PlanningAction::Manage) => ProjectPermission::NotAllowed,
        })
    }
}

#[derive(Debug, Clone)]
pub struct FixedClock {
    now: Arc<Mutex<Timestamp>>,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            now: Arc::new(Mutex::new(
                Timestamp::parse_rfc3339("2026-11-26T15:00:00Z").unwrap(),
            )),
        }
    }
}

impl FixedClock {
    /// A second later, so that what is created next comes after.
    pub fn advance(&self) {
        let mut now = self.now.lock().unwrap();
        *now = now.saturating_add(std::time::Duration::from_secs(1));
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        *self.now.lock().unwrap()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    NotAllowed,
    NotFound,
    SprintNotFound,
    Violation(ceiba_planning::domain::SprintViolation),
    ChangedMeanwhile,
    AnotherSprintActive,
    BoardWithoutSprints,
    DestinationNotPlanned,
    Storage,
}

impl From<ceiba_planning::application::CreateSprintError> for Rejection {
    fn from(error: ceiba_planning::application::CreateSprintError) -> Self {
        use ceiba_planning::application::CreateSprintError as E;
        match error {
            E::NotAllowed => Self::NotAllowed,
            E::NotFound => Self::NotFound,
            E::Violation(violation) => Self::Violation(violation),
            E::Storage(_) => Self::Storage,
        }
    }
}

impl From<ceiba_planning::application::EditSprintError> for Rejection {
    fn from(error: ceiba_planning::application::EditSprintError) -> Self {
        use ceiba_planning::application::EditSprintError as E;
        match error {
            E::NotAllowed => Self::NotAllowed,
            E::NotFound => Self::NotFound,
            E::SprintNotFound => Self::SprintNotFound,
            E::Violation(violation) => Self::Violation(violation),
            E::ChangedMeanwhile => Self::ChangedMeanwhile,
            E::Storage(_) => Self::Storage,
        }
    }
}

impl From<ceiba_planning::application::StartSprintError> for Rejection {
    fn from(error: ceiba_planning::application::StartSprintError) -> Self {
        use ceiba_planning::application::StartSprintError as E;
        match error {
            E::NotAllowed => Self::NotAllowed,
            E::NotFound => Self::NotFound,
            E::SprintNotFound => Self::SprintNotFound,
            E::Violation(violation) => Self::Violation(violation),
            E::ChangedMeanwhile => Self::ChangedMeanwhile,
            E::AnotherSprintActive => Self::AnotherSprintActive,
            E::BoardWithoutSprints => Self::BoardWithoutSprints,
            E::Storage(_) => Self::Storage,
        }
    }
}

impl From<ceiba_planning::application::CloseSprintError> for Rejection {
    fn from(error: ceiba_planning::application::CloseSprintError) -> Self {
        use ceiba_planning::application::CloseSprintError as E;
        match error {
            E::NotAllowed => Self::NotAllowed,
            E::NotFound => Self::NotFound,
            E::SprintNotFound => Self::SprintNotFound,
            E::Violation(violation) => Self::Violation(violation),
            E::ChangedMeanwhile => Self::ChangedMeanwhile,
            E::DestinationNotPlanned => Self::DestinationNotPlanned,
            E::Storage(_) => Self::Storage,
        }
    }
}

/// Remembers every event published after it was stored (E6-3, D56).
#[derive(Debug, Default)]
pub struct RecordingPublisher {
    published: Mutex<Vec<SprintEvent>>,
}

impl RecordingPublisher {
    pub fn published(&self) -> Vec<SprintEvent> {
        self.published.lock().unwrap().clone()
    }
}

impl ceiba_planning::application::ports::EventPublisher for RecordingPublisher {
    async fn publish(&self, event: SprintEvent) -> Result<(), StorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
    }
}

impl From<ceiba_planning::application::ListSprintsError> for Rejection {
    fn from(error: ceiba_planning::application::ListSprintsError) -> Self {
        use ceiba_planning::application::ListSprintsError as E;
        match error {
            E::NotAllowed => Self::NotAllowed,
            E::NotFound => Self::NotFound,
            E::Storage(_) => Self::Storage,
        }
    }
}

#[derive(Debug, World)]
pub struct PlanningWorld {
    pub sprints: InMemorySprintRepository,
    pub access: FakeProjectAccess,
    pub clock: FixedClock,
    pub ids: UuidV7Generator<FixedClock>,
    pub organization: OrganizationId,
    pub accounts: HashMap<String, AccountId>,
    pub projects: HashMap<String, ProjectId>,
    pub last: Option<Result<Sprint, Rejection>>,
    pub last_sprint_id: Option<SprintId>,
    pub listed: Option<Result<Vec<Sprint>, Rejection>>,
    /// The sprints of the scenario by name (E6-3).
    pub named: HashMap<String, SprintId>,
    pub published: RecordingPublisher,
    /// What the scenarios of the versions keep (E7-1).
    pub versions: VersionsState,
    /// The rules of the projects and what is open in the versions (E2-6).
    pub rules: RulesState,
}

impl Default for PlanningWorld {
    fn default() -> Self {
        let clock = FixedClock::default();
        let ids = UuidV7Generator::new(clock.clone());
        Self {
            sprints: InMemorySprintRepository::new(),
            access: FakeProjectAccess::default(),
            clock,
            organization: OrganizationId::new(ids.generate()),
            ids,
            accounts: HashMap::new(),
            projects: HashMap::new(),
            last: None,
            last_sprint_id: None,
            listed: None,
            named: HashMap::new(),
            published: RecordingPublisher::default(),
            versions: VersionsState::default(),
            rules: RulesState::default(),
        }
    }
}

impl PlanningWorld {
    pub fn stored_events(&self) -> Vec<SprintEvent> {
        self.sprints.stored_events()
    }

    pub fn project(&self, key: &str) -> ProjectId {
        self.projects
            .get(key)
            .copied()
            .unwrap_or_else(|| panic!("no project {key:?}"))
    }

    pub fn account(&mut self, username: &str) -> AccountId {
        if let Some(account) = self.accounts.get(username) {
            return *account;
        }
        let account = AccountId::new(self.ids.generate());
        self.accounts.insert(username.to_owned(), account);
        account
    }
}

pub fn role(words: &str) -> Role {
    match words {
        "admin" => Role::Admin,
        "miembro" => Role::Member,
        "solo lectura" => Role::ReadOnly,
        other => panic!("unknown project role {other:?}"),
    }
}

pub fn project_id(world: &PlanningWorld, key: &str) -> ProjectId {
    world.project(key)
}

pub async fn seed_sprint(
    world: &PlanningWorld,
    project: ProjectId,
    name: &str,
    state: ceiba_planning::domain::SprintState,
    created_at: Timestamp,
) -> Sprint {
    let actor = world.accounts.values().next().copied().unwrap();
    let (start_date, end_date) = if state == ceiba_planning::domain::SprintState::Active {
        (Some("2026-12-01"), Some("2026-12-14"))
    } else {
        (None, None)
    };
    let (created, event) = Sprint::create(
        ceiba_planning::domain::SprintId::new(world.ids.generate()),
        world.organization,
        project,
        ceiba_planning::domain::SprintAttributes {
            name,
            goal: None,
            start_date,
            end_date,
        },
        ceiba_planning::domain::SprintCreation {
            event_id: world.ids.generate(),
            actor,
            now: created_at,
        },
    )
    .unwrap();
    let sprint = Sprint::restore(
        created.id(),
        created.organization_id(),
        created.project_id(),
        created.name().clone(),
        created.goal().cloned(),
        created.start_date(),
        created.end_date(),
        state,
        created.revision(),
        created.created_at(),
        created.updated_at(),
    );
    world.sprints.create(sprint.clone(), event).await.unwrap();
    sprint
}

pub fn timestamp(text: &str) -> Timestamp {
    Timestamp::parse_rfc3339(text).unwrap()
}
