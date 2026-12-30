//! The ports the scenarios plug into the router: the in-memory adapters of
//! `ceiba_identity::testing` and the test doubles the scenarios control.

use ceiba_kernel::testing::{InMemoryStorageHealth, InMemoryWriteBudget};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ceiba_ai::testing::{FakeKeyVault, FakeProvider, InMemoryConnectionStore};
use ceiba_email::testing::InMemoryPreferenceRepository;
use ceiba_github::testing::{FakeGitHub, FakeVault, InMemoryRepositoryStore};
use ceiba_http::{
    AiPorts, EmailPorts, GitHubPorts, IdentityPorts, InsightsPorts, IssuePorts, McpPorts,
    NotificationPorts, PlanningPorts, PluginPorts, ProjectPorts, SearchPorts, WorkflowPorts,
};
use ceiba_identity::application::ports::{
    AccountRepository, EventPublisher, PasswordHasher, SaveOutcome, SecurityError, StorageError,
    TeamCodeGenerator,
};
use ceiba_identity::domain::{
    Account, AccountId, IdentityEvent, OrganizationMember, Password, PasswordHash, TeamCode,
    Username,
};
use ceiba_identity::testing::{
    FakePasswordHasher, FakeSessionTokens, InMemoryAccessTokenRepository,
    InMemoryAccountRepository, InMemoryKnownDeviceRepository, InMemoryLoginAttemptRepository,
    InMemoryOrganizationRepository, InMemoryPasswordResetRepository, InMemorySessionRepository,
};
use ceiba_insights::testing::InMemoryProjectLog;
use ceiba_integration::{
    AiCore, EmailCore, GitHubCore, IdentityOrganizationAccess, IssueNotificationsReaction,
    IssuesStatusRetirement, McpCore, NotificationsCore, OpenIssuesOfVersions, PlanningSprints,
    PlanningVersions, ProjectImportTarget, ProjectSearchableIssues, ProjectsInsightsAccess,
    ProjectsIssueAccess, ProjectsPlanningAccess, ProjectsPluginAccess, ProjectsSearchAccess,
    ProjectsWorkflowAccess, RulesOfProjects, SprintClosedReaction, VersionReleasedReaction,
    WorkflowDoneStatuses, WorkflowInitialStatus, WorkflowSprintBoard, WorkflowStatuses,
};
use ceiba_issues::application::ports::{
    EventPublisher as IssueEventPublisher, StorageError as IssueStorageError,
};
use ceiba_issues::domain::IssueEvent;
use ceiba_issues::testing::InMemoryIssueRepository;
use ceiba_kernel::{Clock, Id, IdGenerator, Timestamp};
use ceiba_notifications::testing::InMemoryNotificationRepository;
use ceiba_planning::testing::{InMemorySprintRepository, InMemoryVersionRepository};
use ceiba_plugins::domain::InstalledPlugins;
use ceiba_plugins::testing::{InMemoryPluginChoiceRepository, InMemoryPrograms};
use ceiba_projects::application::ports::{
    CodeGenerationError, EventPublisher as ProjectEventPublisher, ProjectCodeGenerator,
    StorageError as ProjectStorageError,
};
use ceiba_projects::domain::{ProjectCode, ProjectEvent};
use ceiba_projects::testing::InMemoryProjectRepository;
use ceiba_search::testing::{InMemorySavedFilterRepository, SilentFilterEvents};
use ceiba_workflow::application::ports::{
    EventPublisher as WorkflowEventPublisher, StorageError as WorkflowStorageError,
};
use ceiba_workflow::domain::WorkflowEvent;
use ceiba_workflow::testing::InMemoryWorkflowRepository;

/// The message of the storage failure the scenarios provoke: it must reach
/// whoever runs the server, never the client.
pub const STORAGE_FAILURE: &str = "connection to 10.0.0.5:5432 refused (secret-detail)";

/// A clock stopped at the instant the scenario sets. Clones share the same
/// time.
#[derive(Debug, Clone)]
pub struct FixedClock {
    now: Arc<Mutex<Timestamp>>,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            now: Arc::new(Mutex::new(Timestamp::UNIX_EPOCH)),
        }
    }
}

impl FixedClock {
    pub fn set(&self, now: Timestamp) {
        *self.now.lock().unwrap() = now;
    }

    pub fn advance(&self, duration: std::time::Duration) {
        let mut now = self.now.lock().unwrap();
        *now = now.saturating_add(duration);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        *self.now.lock().unwrap()
    }
}

/// Real UUID v7 identifiers; no scenario of the adapter fixes them.
#[derive(Debug, Default)]
pub struct NewIds;

impl IdGenerator for NewIds {
    fn generate(&self) -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }
}

/// Hands out the team codes the scenario queued, in order. With none queued
/// it gives a fixed one, for scenarios that do not care.
#[derive(Debug, Default)]
pub struct QueuedTeamCodeGenerator {
    queued: Mutex<VecDeque<TeamCode>>,
}

impl QueuedTeamCodeGenerator {
    pub fn queue(&self, team_code: TeamCode) {
        self.queued.lock().unwrap().push_back(team_code);
    }
}

impl TeamCodeGenerator for QueuedTeamCodeGenerator {
    fn generate(&self) -> Result<TeamCode, SecurityError> {
        let queued = self.queued.lock().unwrap().pop_front();
        Ok(queued.unwrap_or_else(|| TeamCode::from_entropy([0; TeamCode::LENGTH])))
    }
}

/// Hands out the project codes the scenario queued, in order (E3-5). With
/// none queued it makes one from a counter, different every time, so that
/// every project of a scenario gets its own.
#[derive(Debug, Default)]
pub struct QueuedProjectCodeGenerator {
    queued: Mutex<VecDeque<ProjectCode>>,
    made: Mutex<u64>,
}

impl QueuedProjectCodeGenerator {
    pub fn queue(&self, code: ProjectCode) {
        self.queued.lock().unwrap().push_back(code);
    }
}

impl ProjectCodeGenerator for QueuedProjectCodeGenerator {
    fn generate(&self) -> Result<ProjectCode, CodeGenerationError> {
        if let Some(code) = self.queued.lock().unwrap().pop_front() {
            return Ok(code);
        }
        let mut made = self.made.lock().unwrap();
        *made += 1;
        // One base-32 digit of the counter per symbol: never the same code
        // twice.
        let mut entropy = [0; ProjectCode::LENGTH];
        for (position, symbol) in entropy.iter_mut().enumerate() {
            *symbol = u8::try_from((*made >> (5 * position)) & 31).unwrap();
        }
        Ok(ProjectCode::from_entropy(entropy))
    }
}

/// Remembers every published event.
#[derive(Debug, Default)]
pub struct RecordingEventPublisher {
    published: Mutex<Vec<IdentityEvent>>,
}

impl EventPublisher for RecordingEventPublisher {
    async fn publish(&self, event: IdentityEvent) -> Result<(), StorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
    }
}

/// Remembers every published event of projects.
#[derive(Debug, Default)]
pub struct RecordingProjectEvents {
    published: Mutex<Vec<ProjectEvent>>,
}

impl RecordingProjectEvents {
    pub fn published(&self) -> Vec<ProjectEvent> {
        self.published.lock().unwrap().clone()
    }
}

impl ProjectEventPublisher for RecordingProjectEvents {
    async fn publish(&self, event: ProjectEvent) -> Result<(), ProjectStorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
    }
}

/// Remembers every published event of workflow.
#[derive(Debug, Default)]
pub struct RecordingWorkflowEvents {
    published: Mutex<Vec<WorkflowEvent>>,
}

impl WorkflowEventPublisher for RecordingWorkflowEvents {
    async fn publish(&self, event: WorkflowEvent) -> Result<(), WorkflowStorageError> {
        self.published.lock().unwrap().push(event);
        Ok(())
    }
}

/// Delivers each event of issues to the notifications plugin at once, as
/// the delivery of the server does an instant later (D29, D72).
#[derive(Debug)]
pub struct NotifyAtOnce {
    reaction:
        IssueNotificationsReaction<InMemoryNotificationRepository, TestCore, FixedClock, NewIds>,
}

/// What the plugin asks of the modules: the bridge of `ceiba-integration`
/// over the same in-memory repositories as the API.
pub type TestCore = NotificationsCore<
    InMemoryAccountRepository,
    InMemoryOrganizationRepository,
    InMemoryProjectRepository,
    TestAccess,
    InMemoryIssueRepository,
    InMemoryPluginChoiceRepository,
    TellsNobody,
    FixedClock,
    NewIds,
>;

/// What the MCP plugin asks of the modules, over the same repositories.
pub type TestMcpCore = McpCore<
    InMemoryAccountRepository,
    InMemoryProjectRepository,
    TestAccess,
    InMemoryWorkflowRepository,
    InMemorySprintRepository,
    InMemoryIssueRepository,
    InMemoryPluginChoiceRepository,
    TellsNobody,
    FixedClock,
    NewIds,
>;

/// What the AI plugin asks of the modules, over the same repositories.
pub type TestAiCore = AiCore<
    InMemoryAccountRepository,
    InMemoryOrganizationRepository,
    InMemoryProjectRepository,
    TestAccess,
    InMemoryWorkflowRepository,
    InMemorySprintRepository,
    InMemoryIssueRepository,
    InMemoryPluginChoiceRepository,
    TellsNobody,
    FixedClock,
    NewIds,
>;

/// What the GitHub plugin asks of the modules, over the same repositories.
pub type TestGitHubCore = GitHubCore<
    InMemoryProjectRepository,
    TestAccess,
    InMemoryIssueRepository,
    InMemoryPluginChoiceRepository,
>;

/// What the email plugin asks of the modules, over the same repositories.
pub type TestEmailCore = EmailCore<
    InMemoryAccountRepository,
    InMemoryOrganizationRepository,
    InMemoryPluginChoiceRepository,
    InMemoryNotificationRepository,
    TestCore,
    FixedClock,
>;

impl IssueEventPublisher for NotifyAtOnce {
    async fn publish(&self, event: IssueEvent) -> Result<(), IssueStorageError> {
        use ceiba_kernel::EventHandler as _;
        self.reaction
            .handle(&event)
            .await
            .map_err(|error| IssueStorageError {
                message: error.message,
            })
    }
}

/// What issues asks of projects and of workflow: the bridges of
/// `ceiba-integration` over the same in-memory repositories (D40, D43).
pub type TestIssueAccess = ProjectsIssueAccess<InMemoryProjectRepository, TestAccess>;
pub type TestInitialStatus = WorkflowInitialStatus<InMemoryWorkflowRepository>;
pub type TestWorkflowStatus = WorkflowStatuses<InMemoryWorkflowRepository>;
pub type TestIssueSprints = PlanningSprints<InMemorySprintRepository>;

/// What issues asks about a version (D84), the same way.
pub type TestIssueVersions = PlanningVersions<InMemoryVersionRepository>;

/// The rules of the projects (D86), and what planning asks for one of them.
pub type TestRules = RulesOfProjects<InMemoryProjectRepository>;
pub type TestSprintBoard = WorkflowSprintBoard<InMemoryWorkflowRepository>;
pub type TestOpenIssues = OpenIssuesOfVersions<InMemoryIssueRepository, InMemoryWorkflowRepository>;

/// Delivers a closed sprint, or a released version (D84), to its reaction of
/// issues at once, as the
/// delivery of the server does an instant later (D29, D56), so a scenario
/// sees the issues moved right after the answer.
#[derive(Debug)]
pub struct DeliverAtOnce {
    reaction: SprintClosedReaction<
        InMemoryIssueRepository,
        WorkflowDoneStatuses<InMemoryWorkflowRepository>,
        TellsNobody,
        NewIds,
    >,
    versions: VersionReleasedReaction<
        InMemoryIssueRepository,
        WorkflowDoneStatuses<InMemoryWorkflowRepository>,
        TellsNobody,
        NewIds,
    >,
}

/// An issue publisher that tells nobody: the events are already stored.
#[derive(Debug)]
pub struct TellsNobody;

impl IssueEventPublisher for TellsNobody {
    async fn publish(&self, _event: IssueEvent) -> Result<(), IssueStorageError> {
        Ok(())
    }
}

impl ceiba_planning::application::ports::EventPublisher for DeliverAtOnce {
    async fn publish(
        &self,
        event: ceiba_planning::domain::SprintEvent,
    ) -> Result<(), ceiba_planning::application::ports::StorageError> {
        use ceiba_kernel::EventHandler as _;
        self.reaction.handle(&event).await.map_err(|error| {
            ceiba_planning::application::ports::StorageError {
                message: error.message,
            }
        })
    }
}

impl ceiba_planning::application::ports::VersionEventPublisher for DeliverAtOnce {
    async fn publish(
        &self,
        event: ceiba_planning::domain::VersionEvent,
    ) -> Result<(), ceiba_planning::application::ports::StorageError> {
        use ceiba_kernel::EventHandler as _;
        self.versions.handle(&event).await.map_err(|error| {
            ceiba_planning::application::ports::StorageError {
                message: error.message,
            }
        })
    }
}

/// Where an imported file creates its issues and statuses (E8-5).
pub type TestImportTarget = ProjectImportTarget<
    InMemoryAccountRepository,
    InMemoryProjectRepository,
    TestAccess,
    InMemoryWorkflowRepository,
    InMemorySprintRepository,
    InMemoryVersionRepository,
    InMemoryIssueRepository,
    NotifyAtOnce,
    RecordingWorkflowEvents,
    FixedClock,
    NewIds,
>;

/// What workflow asks of issues while removing a status: the bridge of
/// `ceiba-integration` over in-memory issues (D42).
pub type TestStatusRetirement = IssuesStatusRetirement<InMemoryIssueRepository>;

/// What workflow asks of projects: the bridge of `ceiba-integration` over
/// the same in-memory projects the API uses.
pub type TestWorkflowAccess = ProjectsWorkflowAccess<InMemoryProjectRepository, TestAccess>;
/// What planning asks of projects: the bridge of `ceiba-integration` over
/// the same in-memory repositories as the API.
pub type TestProjectPluginAccess = ProjectsPluginAccess<InMemoryProjectRepository, TestAccess>;
pub type TestPlanningAccess = ProjectsPlanningAccess<InMemoryProjectRepository, TestAccess>;

/// What search asks of projects and of the modules that own what a query
/// names (E8-1), over the same repositories.
pub type TestSearchAccess = ProjectsSearchAccess<InMemoryProjectRepository, TestAccess>;
type TestInsightsAccess = ProjectsInsightsAccess<InMemoryProjectRepository, TestAccess>;
pub type TestSearchableIssues = ProjectSearchableIssues<
    InMemoryAccountRepository,
    InMemoryProjectRepository,
    TestAccess,
    InMemoryWorkflowRepository,
    InMemorySprintRepository,
    InMemoryVersionRepository,
    InMemoryIssueRepository,
>;

/// What projects asks of identity: the bridge of `ceiba-integration` over
/// the same in-memory accounts and organizations the API uses.
pub type TestAccess =
    IdentityOrganizationAccess<InMemoryAccountRepository, InMemoryOrganizationRepository>;

/// The in-memory accounts, which the scenario can make fail as a database
/// that is down would.
#[derive(Debug, Default)]
pub struct FailingAccounts {
    pub inner: InMemoryAccountRepository,
    failing: AtomicBool,
    /// Only saves fail: reads still work, so a request authenticates and
    /// then fails (E19-1).
    failing_saves: AtomicBool,
}

impl FailingAccounts {
    pub fn start_failing(&self) {
        self.failing.store(true, Ordering::SeqCst);
    }

    pub fn start_failing_saves(&self) {
        self.failing_saves.store(true, Ordering::SeqCst);
    }

    fn check(&self) -> Result<(), StorageError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(StorageError {
                message: STORAGE_FAILURE.to_owned(),
            });
        }
        Ok(())
    }
}

impl AccountRepository for FailingAccounts {
    async fn find_by_id(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        self.check()?;
        self.inner.find_by_id(id).await
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        self.check()?;
        self.inner.find_by_username(username).await
    }

    async fn save(
        &self,
        account: &Account,
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        self.check()?;
        if self.failing_saves.load(Ordering::SeqCst) {
            return Err(StorageError {
                message: STORAGE_FAILURE.to_owned(),
            });
        }
        self.inner.save(account, events).await
    }

    async fn save_password_reset(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        self.check()?;
        if self.failing_saves.load(Ordering::SeqCst) {
            return Err(StorageError {
                message: STORAGE_FAILURE.to_owned(),
            });
        }
        self.inner
            .save_password_reset(account, memberships, events)
            .await
    }

    async fn save_activation(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        self.check()?;
        if self.failing_saves.load(Ordering::SeqCst) {
            return Err(StorageError {
                message: STORAGE_FAILURE.to_owned(),
            });
        }
        self.inner
            .save_activation(account, memberships, events)
            .await
    }

    async fn find_by_ids(&self, ids: &[AccountId]) -> Result<Vec<Account>, StorageError> {
        self.check()?;
        self.inner.find_by_ids(ids).await
    }

    async fn find_local(&self) -> Result<Option<Account>, StorageError> {
        self.check()?;
        self.inner.find_local().await
    }
}

/// How long a held check waits at most. Only a safety net: a scenario
/// always lets its checks go, and the world lets them all go when it is
/// dropped, even after a failed step.
const LONGEST_HOLD: Duration = Duration::from_secs(10);

#[derive(Debug, Default)]
struct GateState {
    /// How many of the next checks stop at the gate.
    to_hold: usize,
    /// Checks stopped at the gate right now.
    inside: usize,
    /// Checks the scenario let go that have not left yet.
    released: usize,
    /// Every check passes, held or not.
    open: bool,
}

/// The fake hasher with a gate: the scenario can make the next checks stop
/// inside `hash` or `verify`, as a slow Argon2id would, until it lets them
/// go. The port is synchronous, so a held check blocks its thread.
#[derive(Debug, Default)]
pub struct GatedHasher {
    inner: FakePasswordHasher,
    gate: Mutex<GateState>,
    changed: Condvar,
}

impl GatedHasher {
    /// The next `count` checks stop at the gate.
    pub fn hold(&self, count: usize) {
        self.gate.lock().unwrap().to_hold += count;
    }

    /// How many checks are stopped at the gate.
    pub fn inside(&self) -> usize {
        self.gate.lock().unwrap().inside
    }

    /// Lets one held check go.
    pub fn release_one(&self) {
        self.gate.lock().unwrap().released += 1;
        self.changed.notify_all();
    }

    /// Lets every check go, now and from now on.
    pub fn open(&self) {
        // Recovered if poisoned: this runs while a failed scenario unwinds.
        let mut gate = self
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        gate.open = true;
        drop(gate);
        self.changed.notify_all();
    }

    fn pass(&self) {
        let mut gate = self
            .gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if gate.open || gate.to_hold == 0 {
            return;
        }
        gate.to_hold -= 1;
        gate.inside += 1;
        let deadline = Instant::now() + LONGEST_HOLD;
        loop {
            if gate.open {
                break;
            }
            if gate.released > 0 {
                gate.released -= 1;
                break;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            gate = self
                .changed
                .wait_timeout(gate, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        gate.inside -= 1;
    }
}

impl PasswordHasher for GatedHasher {
    fn hash(&self, password: &Password) -> Result<PasswordHash, SecurityError> {
        self.pass();
        self.inner.hash(password)
    }

    fn verify(&self, plaintext: &str, hash: &PasswordHash) -> Result<bool, SecurityError> {
        self.pass();
        self.inner.verify(plaintext, hash)
    }
}

/// The ports of the scenarios: one in-memory storage for accounts,
/// organizations and reset codes, as one database would be.
#[derive(Debug)]
pub struct TestPorts {
    pub accounts: FailingAccounts,
    pub organizations: InMemoryOrganizationRepository,
    pub sessions: InMemorySessionRepository,
    pub password_resets: InMemoryPasswordResetRepository,
    pub login_attempts: InMemoryLoginAttemptRepository,
    pub known_devices: InMemoryKnownDeviceRepository,
    pub access_tokens: InMemoryAccessTokenRepository,
    pub hasher: GatedHasher,
    pub tokens: FakeSessionTokens,
    pub team_codes: QueuedTeamCodeGenerator,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: NewIds,
    pub projects: InMemoryProjectRepository,
    pub access: TestAccess,
    pub project_events: RecordingProjectEvents,
    pub project_codes: QueuedProjectCodeGenerator,
    pub workflows: InMemoryWorkflowRepository,
    pub workflow_access: TestWorkflowAccess,
    pub issues: InMemoryIssueRepository,
    pub status_retirement: TestStatusRetirement,
    pub workflow_events: RecordingWorkflowEvents,
    pub issue_access: TestIssueAccess,
    pub initial_status: TestInitialStatus,
    pub workflow_status: TestWorkflowStatus,
    pub issue_sprints: TestIssueSprints,
    pub issue_versions: TestIssueVersions,
    pub rules: TestRules,
    pub open_issues: TestOpenIssues,
    pub sprint_board: TestSprintBoard,
    pub planning_events: DeliverAtOnce,
    pub issue_events: NotifyAtOnce,
    pub notifications: InMemoryNotificationRepository,
    pub notifications_core: TestCore,
    pub mcp_core: TestMcpCore,
    pub email_preferences: InMemoryPreferenceRepository,
    pub email_core: TestEmailCore,
    pub can_send_email: AtomicBool,
    pub ai_connections: InMemoryConnectionStore,
    pub ai_core: TestAiCore,
    pub ai_provider: FakeProvider,
    pub key_vault: FakeKeyVault,
    pub github_core: TestGitHubCore,
    pub github: FakeGitHub,
    pub vault: FakeVault,
    pub repositories: InMemoryRepositoryStore,
    pub sprints: InMemorySprintRepository,
    pub versions: InMemoryVersionRepository,
    pub planning_access: TestPlanningAccess,
    pub project_plugin_access: TestProjectPluginAccess,
    pub saved_filters: InMemorySavedFilterRepository,
    pub project_log: InMemoryProjectLog,
    pub insights_access: TestInsightsAccess,
    pub search_access: TestSearchAccess,
    pub searchable_issues: TestSearchableIssues,
    pub import_target: TestImportTarget,
    pub plugin_choices: InMemoryPluginChoiceRepository,
    pub plugin_programs: InMemoryPrograms,
    pub write_budget: InMemoryWriteBudget,
    pub health: InMemoryStorageHealth,
}

impl Default for TestPorts {
    fn default() -> Self {
        Self::with_plugins(InstalledPlugins::default())
    }
}

impl TestPorts {
    /// Those of an installation with only these plugins (E11-1).
    pub fn with_plugins(installed: InstalledPlugins) -> Self {
        let accounts = FailingAccounts::default();
        let organizations = accounts.inner.organizations();
        let password_resets = accounts.inner.password_resets();
        let access = IdentityOrganizationAccess::new(accounts.inner.clone(), organizations.clone());
        let projects = InMemoryProjectRepository::default();
        let workflow_access = ProjectsWorkflowAccess::new(projects.clone(), access.clone());
        let clock = FixedClock::default();
        let issues = InMemoryIssueRepository::new();
        let status_retirement = IssuesStatusRetirement::new(issues.clone());
        let workflows = InMemoryWorkflowRepository::new();
        let issue_access = ProjectsIssueAccess::new(projects.clone(), access.clone());
        let planning_access = ProjectsPlanningAccess::new(projects.clone(), access.clone());
        let project_plugin_access = ProjectsPluginAccess::new(projects.clone(), access.clone());
        let insights_access = ProjectsInsightsAccess::new(projects.clone(), access.clone());
        let search_access = ProjectsSearchAccess::new(projects.clone(), access.clone());
        let initial_status = WorkflowInitialStatus::new(workflows.clone());
        let workflow_status = WorkflowStatuses::new(workflows.clone());
        let sprints = InMemorySprintRepository::new();
        let issue_sprints = PlanningSprints::new(sprints.clone());
        let versions = InMemoryVersionRepository::new();
        let issue_versions = PlanningVersions::new(versions.clone());
        let rules = RulesOfProjects::new(projects.clone());
        let open_issues = OpenIssuesOfVersions::new(issues.clone(), workflows.clone());
        let sprint_board = WorkflowSprintBoard::new(workflows.clone());
        let planning_events = DeliverAtOnce {
            reaction: SprintClosedReaction::new(
                issues.clone(),
                WorkflowDoneStatuses::new(workflows.clone()),
                TellsNobody,
                NewIds,
            ),
            versions: VersionReleasedReaction::new(
                issues.clone(),
                WorkflowDoneStatuses::new(workflows.clone()),
                TellsNobody,
                NewIds,
            ),
        };
        let plugin_choices = InMemoryPluginChoiceRepository::new().on(installed);
        let notifications = InMemoryNotificationRepository::new();
        let core = || TestCore {
            accounts: accounts.inner.clone(),
            organizations: organizations.clone(),
            access: issue_access.clone(),
            issues: issues.clone(),
            choices: plugin_choices.clone(),
            events: TellsNobody,
            clock: clock.clone(),
            ids: NewIds,
        };
        let issue_events = NotifyAtOnce {
            reaction: IssueNotificationsReaction::new(
                notifications.clone(),
                core(),
                clock.clone(),
                NewIds,
            ),
        };
        let notifications_core = core();
        let projects_core = || TestMcpCore {
            accounts: accounts.inner.clone(),
            projects: projects.clone(),
            organizations: access.clone(),
            workflows: workflows.clone(),
            workflow_access: ProjectsWorkflowAccess::new(projects.clone(), access.clone()),
            sprints: sprints.clone(),
            planning_access: ProjectsPlanningAccess::new(projects.clone(), access.clone()),
            issues: issues.clone(),
            issue_access: issue_access.clone(),
            initial_status: WorkflowInitialStatus::new(workflows.clone()),
            statuses: WorkflowStatuses::new(workflows.clone()),
            issue_sprints: PlanningSprints::new(sprints.clone()),
            choices: plugin_choices.clone(),
            events: TellsNobody,
            clock: clock.clone(),
            ids: NewIds,
        };
        let ai_core = TestAiCore {
            organizations: organizations.clone(),
            projects: projects_core(),
        };
        let mcp_core = projects_core();
        let email_core = TestEmailCore {
            accounts: accounts.inner.clone(),
            organizations: organizations.clone(),
            choices: plugin_choices.clone(),
            notifications: notifications.clone(),
            bell: core(),
            clock: clock.clone(),
        };
        let github_core = TestGitHubCore {
            projects: projects.clone(),
            organizations: access.clone(),
            issues: issues.clone(),
            access: issue_access.clone(),
            choices: plugin_choices.clone(),
        };
        let searchable_issues = ProjectSearchableIssues {
            accounts: accounts.inner.clone(),
            projects: projects.clone(),
            organizations: access.clone(),
            workflows: workflows.clone(),
            sprints: sprints.clone(),
            versions: versions.clone(),
            issues: issues.clone(),
        };
        let import_target = ProjectImportTarget {
            accounts: accounts.inner.clone(),
            projects: projects.clone(),
            organizations: access.clone(),
            workflows: workflows.clone(),
            workflow_access: ProjectsWorkflowAccess::new(projects.clone(), access.clone()),
            retirement: IssuesStatusRetirement::new(issues.clone()),
            sprints: sprints.clone(),
            versions: versions.clone(),
            issues: issues.clone(),
            issue_access: issue_access.clone(),
            initial_status: WorkflowInitialStatus::new(workflows.clone()),
            statuses: WorkflowStatuses::new(workflows.clone()),
            issue_sprints: PlanningSprints::new(sprints.clone()),
            issue_versions: PlanningVersions::new(versions.clone()),
            issue_events: NotifyAtOnce {
                reaction: IssueNotificationsReaction::new(
                    notifications.clone(),
                    core(),
                    clock.clone(),
                    NewIds,
                ),
            },
            workflow_events: RecordingWorkflowEvents::default(),
            clock: clock.clone(),
            ids: NewIds,
        };
        Self {
            import_target,
            accounts,
            organizations,
            sessions: InMemorySessionRepository::default(),
            password_resets,
            login_attempts: InMemoryLoginAttemptRepository::default(),
            known_devices: InMemoryKnownDeviceRepository::default(),
            access_tokens: InMemoryAccessTokenRepository::default(),
            hasher: GatedHasher::default(),
            tokens: FakeSessionTokens::default(),
            team_codes: QueuedTeamCodeGenerator::default(),
            events: RecordingEventPublisher::default(),
            clock,
            ids: NewIds,
            projects,
            access,
            project_events: RecordingProjectEvents::default(),
            project_codes: QueuedProjectCodeGenerator::default(),
            workflows,
            workflow_access,
            issues,
            status_retirement,
            workflow_events: RecordingWorkflowEvents::default(),
            issue_access,
            initial_status,
            workflow_status,
            issue_sprints,
            issue_versions,
            rules,
            open_issues,
            sprint_board,
            planning_events,
            issue_events,
            notifications_core,
            mcp_core,
            email_preferences: InMemoryPreferenceRepository::default(),
            email_core,
            can_send_email: AtomicBool::new(false),
            ai_connections: InMemoryConnectionStore::default(),
            ai_core,
            ai_provider: FakeProvider::default(),
            key_vault: FakeKeyVault {
                key: Some("key".to_owned()),
            },
            github_core,
            github: FakeGitHub::default(),
            vault: FakeVault {
                key: Some("key".to_owned()),
            },
            repositories: InMemoryRepositoryStore::default(),
            notifications,
            sprints,
            versions,
            planning_access,
            project_plugin_access,
            saved_filters: InMemorySavedFilterRepository::default(),
            project_log: InMemoryProjectLog::new(),
            insights_access,
            search_access,
            searchable_issues,
            plugin_choices,
            plugin_programs: InMemoryPrograms::default(),
            write_budget: InMemoryWriteBudget::new(),
            health: InMemoryStorageHealth::default(),
        }
    }
}

impl IdentityPorts for TestPorts {
    type Health = InMemoryStorageHealth;
    type Accounts = FailingAccounts;
    type Organizations = InMemoryOrganizationRepository;
    type Sessions = InMemorySessionRepository;
    type PasswordResets = InMemoryPasswordResetRepository;
    type LoginAttempts = InMemoryLoginAttemptRepository;
    type KnownDevices = InMemoryKnownDeviceRepository;
    type AccessTokens = InMemoryAccessTokenRepository;
    type Hasher = GatedHasher;
    type Tokens = FakeSessionTokens;
    type TeamCodes = QueuedTeamCodeGenerator;
    type Events = RecordingEventPublisher;
    type Clock = FixedClock;
    type Ids = NewIds;
    type WriteBudget = InMemoryWriteBudget;

    fn health(&self) -> &Self::Health {
        &self.health
    }
    fn accounts(&self) -> &Self::Accounts {
        &self.accounts
    }
    fn organizations(&self) -> &Self::Organizations {
        &self.organizations
    }
    fn sessions(&self) -> &Self::Sessions {
        &self.sessions
    }
    fn password_resets(&self) -> &Self::PasswordResets {
        &self.password_resets
    }
    fn login_attempts(&self) -> &Self::LoginAttempts {
        &self.login_attempts
    }
    fn known_devices(&self) -> &Self::KnownDevices {
        &self.known_devices
    }
    fn access_tokens(&self) -> &Self::AccessTokens {
        &self.access_tokens
    }
    fn hasher(&self) -> &Self::Hasher {
        &self.hasher
    }
    fn tokens(&self) -> &Self::Tokens {
        &self.tokens
    }
    fn team_codes(&self) -> &Self::TeamCodes {
        &self.team_codes
    }
    fn events(&self) -> &Self::Events {
        &self.events
    }
    fn clock(&self) -> &Self::Clock {
        &self.clock
    }
    fn ids(&self) -> &Self::Ids {
        &self.ids
    }
    fn write_budget(&self) -> &Self::WriteBudget {
        &self.write_budget
    }
}

impl ProjectPorts for TestPorts {
    type Projects = InMemoryProjectRepository;
    type Access = TestAccess;
    type ProjectEvents = RecordingProjectEvents;
    type ProjectCodes = QueuedProjectCodeGenerator;

    fn projects(&self) -> &Self::Projects {
        &self.projects
    }
    fn organization_access(&self) -> &Self::Access {
        &self.access
    }
    fn project_events(&self) -> &Self::ProjectEvents {
        &self.project_events
    }
    fn project_codes(&self) -> &Self::ProjectCodes {
        &self.project_codes
    }
}

impl WorkflowPorts for TestPorts {
    type Workflows = InMemoryWorkflowRepository;
    type WorkflowAccess = TestWorkflowAccess;
    type StatusRetirement = TestStatusRetirement;
    type WorkflowEvents = RecordingWorkflowEvents;
    type ActiveSprints = TestIssueSprints;

    fn workflows(&self) -> &Self::Workflows {
        &self.workflows
    }
    fn workflow_access(&self) -> &Self::WorkflowAccess {
        &self.workflow_access
    }
    fn status_retirement(&self) -> &Self::StatusRetirement {
        &self.status_retirement
    }
    fn workflow_events(&self) -> &Self::WorkflowEvents {
        &self.workflow_events
    }
    fn active_sprints(&self) -> &Self::ActiveSprints {
        &self.issue_sprints
    }
}

impl IssuePorts for TestPorts {
    type Issues = InMemoryIssueRepository;
    type IssueAccess = TestIssueAccess;
    type InitialStatus = TestInitialStatus;
    type WorkflowStatus = TestWorkflowStatus;
    type IssueSprints = TestIssueSprints;
    type IssueVersions = TestIssueVersions;
    type IssueRules = TestRules;
    type IssueEvents = NotifyAtOnce;

    fn issues(&self) -> &Self::Issues {
        &self.issues
    }
    fn issue_access(&self) -> &Self::IssueAccess {
        &self.issue_access
    }
    fn initial_status(&self) -> &Self::InitialStatus {
        &self.initial_status
    }
    fn workflow_status(&self) -> &Self::WorkflowStatus {
        &self.workflow_status
    }
    fn issue_sprints(&self) -> &Self::IssueSprints {
        &self.issue_sprints
    }
    fn issue_versions(&self) -> &Self::IssueVersions {
        &self.issue_versions
    }
    fn issue_rules(&self) -> &Self::IssueRules {
        &self.rules
    }
    fn issue_events(&self) -> &Self::IssueEvents {
        &self.issue_events
    }
}

impl PlanningPorts for TestPorts {
    type Sprints = InMemorySprintRepository;
    type Versions = InMemoryVersionRepository;
    type PlanningAccess = TestPlanningAccess;
    type PlanningRules = TestRules;
    type OpenIssues = TestOpenIssues;
    type SprintBoard = TestSprintBoard;
    type PlanningEvents = DeliverAtOnce;
    type VersionEvents = DeliverAtOnce;

    fn sprints(&self) -> &Self::Sprints {
        &self.sprints
    }
    fn versions(&self) -> &Self::Versions {
        &self.versions
    }
    fn planning_access(&self) -> &Self::PlanningAccess {
        &self.planning_access
    }
    fn planning_rules(&self) -> &Self::PlanningRules {
        &self.rules
    }
    fn open_issues(&self) -> &Self::OpenIssues {
        &self.open_issues
    }
    fn sprint_board(&self) -> &Self::SprintBoard {
        &self.sprint_board
    }
    fn planning_events(&self) -> &Self::PlanningEvents {
        &self.planning_events
    }
    fn version_events(&self) -> &Self::VersionEvents {
        &self.planning_events
    }
}

impl SearchPorts for TestPorts {
    type SavedFilters = InMemorySavedFilterRepository;
    type SearchAccess = TestSearchAccess;
    type SearchableIssues = TestSearchableIssues;
    type FilterEvents = SilentFilterEvents;
    type ImportTarget = TestImportTarget;

    fn saved_filters(&self) -> &Self::SavedFilters {
        &self.saved_filters
    }
    fn search_access(&self) -> &Self::SearchAccess {
        &self.search_access
    }
    fn searchable_issues(&self) -> &Self::SearchableIssues {
        &self.searchable_issues
    }
    fn filter_events(&self) -> &Self::FilterEvents {
        &SilentFilterEvents
    }
    fn import_target(&self) -> &Self::ImportTarget {
        &self.import_target
    }
}

impl InsightsPorts for TestPorts {
    type ProjectLog = InMemoryProjectLog;
    type InsightsAccess = TestInsightsAccess;

    fn project_log(&self) -> &Self::ProjectLog {
        &self.project_log
    }
    fn insights_access(&self) -> &Self::InsightsAccess {
        &self.insights_access
    }
}

impl PluginPorts for TestPorts {
    type PluginChoices = InMemoryPluginChoiceRepository;
    type PluginAccess = TestAccess;
    type ProjectPluginAccess = TestProjectPluginAccess;
    type PluginPrograms = InMemoryPrograms;

    fn plugin_choices(&self) -> &Self::PluginChoices {
        &self.plugin_choices
    }
    fn plugin_access(&self) -> &Self::PluginAccess {
        &self.access
    }
    fn project_plugin_access(&self) -> &Self::ProjectPluginAccess {
        &self.project_plugin_access
    }
    fn plugin_programs(&self) -> &Self::PluginPrograms {
        &self.plugin_programs
    }
}

impl NotificationPorts for TestPorts {
    type Notifications = InMemoryNotificationRepository;
    type NotificationsCore = TestCore;

    fn notifications(&self) -> &Self::Notifications {
        &self.notifications
    }
    fn notifications_core(&self) -> &Self::NotificationsCore {
        &self.notifications_core
    }
}

impl AiPorts for TestPorts {
    type AiConnections = InMemoryConnectionStore;
    type AiCore = TestAiCore;
    type AiProvider = FakeProvider;
    type KeyVault = FakeKeyVault;

    fn ai_connections(&self) -> &Self::AiConnections {
        &self.ai_connections
    }
    fn ai_core(&self) -> &Self::AiCore {
        &self.ai_core
    }
    fn ai_provider(&self) -> &Self::AiProvider {
        &self.ai_provider
    }
    fn key_vault(&self) -> &Self::KeyVault {
        &self.key_vault
    }
}

impl GitHubPorts for TestPorts {
    type Repositories = InMemoryRepositoryStore;
    type GitHubCore = TestGitHubCore;
    type GitHub = FakeGitHub;
    type Vault = FakeVault;

    fn repositories(&self) -> &Self::Repositories {
        &self.repositories
    }
    fn github_core(&self) -> &Self::GitHubCore {
        &self.github_core
    }
    fn github(&self) -> &Self::GitHub {
        &self.github
    }
    fn vault(&self) -> &Self::Vault {
        &self.vault
    }
    fn github_every(&self) -> std::time::Duration {
        std::time::Duration::from_secs(300)
    }
}

impl EmailPorts for TestPorts {
    type EmailPreferences = InMemoryPreferenceRepository;
    type EmailCore = TestEmailCore;

    fn email_preferences(&self) -> &Self::EmailPreferences {
        &self.email_preferences
    }
    fn email_core(&self) -> &Self::EmailCore {
        &self.email_core
    }
    fn can_send_email(&self) -> bool {
        self.can_send_email.load(Ordering::SeqCst)
    }
}

impl McpPorts for TestPorts {
    type McpCore = TestMcpCore;

    fn mcp_core(&self) -> &Self::McpCore {
        &self.mcp_core
    }
}
