//! The real implementations of the ports the HTTP adapter calls the use
//! cases with.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use ceiba_http::{
    AiPorts, EmailPorts, GitHubPorts, IdentityPorts, InsightsPorts, IssuePorts, McpPorts,
    NotificationPorts, PlanningPorts, PluginPorts, ProjectPorts, SearchPorts, WorkflowPorts,
};
use ceiba_identity::application::ports::{EventPublisher as IdentityEventPublisher, StorageError};
use ceiba_identity::domain::IdentityEvent;
use ceiba_integration::{
    AiCore, EmailCore, GitHubCore, IdentityOrganizationAccess, IssuesStatusRetirement, McpCore,
    NotificationsCore, OpenIssuesOfVersions, PlanningSprints, PlanningVersions,
    ProjectImportTarget, ProjectSearchableIssues, ProjectsInsightsAccess, ProjectsIssueAccess,
    ProjectsPlanningAccess, ProjectsPluginAccess, ProjectsSearchAccess, ProjectsWorkflowAccess,
    RulesOfProjects, WorkflowInitialStatus, WorkflowSprintBoard, WorkflowStatuses,
};
use ceiba_issues::application::ports::{
    EventPublisher as IssuesEventPublisher, StorageError as IssuesStorageError,
};
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::{SystemClock, UuidV7Generator};
use ceiba_planning::application::ports::{
    EventPublisher as PlanningEventPublisher, VersionEventPublisher,
};
use ceiba_planning::domain::{SprintEvent, VersionEvent};
use ceiba_projects::application::ports::{
    EventPublisher as ProjectsEventPublisher, StorageError as ProjectsStorageError,
};
use ceiba_projects::domain::ProjectEvent;
use ceiba_search::application::ports::{FilterEventPublisher, StorageError as SearchStorageError};
use ceiba_search::domain::FilterEvent;
use ceiba_security::{
    Argon2idPasswordHasher, RandomProjectCodeGenerator, RandomSessionTokens,
    RandomTeamCodeGenerator, SecretVault,
};
use ceiba_workflow::application::ports::{
    EventPublisher as WorkflowEventPublisher, StorageError as WorkflowStorageError,
};
use ceiba_workflow::domain::WorkflowEvent;
use tokio::sync::watch;

use crate::engine::Engine;
use crate::github::GitHubSettings;
use crate::hasher::YieldingPasswordHasher;
use crate::outside::Outside;

/// Wakes the delivery of events to their subscribers (D29).
///
/// The log guarantees delivery: every event is stored in `change_event` in
/// the same transaction as its change (D12, D18), and the delivery reads it
/// from there, so nothing is lost if this wake-up never happens. Publishing
/// only shortens the wait for the next pass, which would come within
/// [`DELIVERY_INTERVAL`](crate::DELIVERY_INTERVAL) anyway. It is the
/// `EventPublisher` of identity and of projects.
///
/// Clones share the wake-ups. Every subscriber of the delivery waits on its
/// own ([`Self::subscribe`]): a call to `publish` while one is busy is
/// remembered for that one, so its next wait ends at once.
#[derive(Debug, Default, Clone)]
pub struct DeliveryWaker {
    published: Arc<watch::Sender<()>>,
}

/// What one subscriber waits on to learn that something was published.
#[derive(Debug)]
pub struct DeliveryWakeUps {
    published: watch::Receiver<()>,
    /// Keeps the sender alive: without it, waiting would end at once.
    _waker: DeliveryWaker,
}

impl DeliveryWakeUps {
    /// Completes when something was published since the last time it
    /// completed, or since it subscribed.
    pub async fn notified(&mut self) {
        // Never an error: `_waker` keeps the sender alive.
        let _ = self.published.changed().await;
    }
}

impl DeliveryWaker {
    pub fn new() -> Self {
        Self::default()
    }

    /// The wake-ups from now on, for one subscriber.
    pub fn subscribe(&self) -> DeliveryWakeUps {
        DeliveryWakeUps {
            published: self.published.subscribe(),
            _waker: self.clone(),
        }
    }

    /// Ends the current or next wait of every subscriber: what publishing an
    /// event does.
    pub fn wake(&self) {
        self.published.send_replace(());
    }
}

impl IdentityEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: IdentityEvent) -> Result<(), StorageError> {
        self.wake();
        Ok(())
    }
}

impl ProjectsEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: ProjectEvent) -> Result<(), ProjectsStorageError> {
        self.wake();
        Ok(())
    }
}

impl WorkflowEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: WorkflowEvent) -> Result<(), WorkflowStorageError> {
        self.wake();
        Ok(())
    }
}

impl PlanningEventPublisher for DeliveryWaker {
    async fn publish(
        &self,
        _event: SprintEvent,
    ) -> Result<(), ceiba_planning::application::ports::StorageError> {
        self.wake();
        Ok(())
    }
}

impl VersionEventPublisher for DeliveryWaker {
    async fn publish(
        &self,
        _event: VersionEvent,
    ) -> Result<(), ceiba_planning::application::ports::StorageError> {
        self.wake();
        Ok(())
    }
}

impl FilterEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: FilterEvent) -> Result<(), SearchStorageError> {
        self.wake();
        Ok(())
    }
}

impl IssuesEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: IssueEvent) -> Result<(), IssuesStorageError> {
        self.wake();
        Ok(())
    }
}

/// What the notifications plugin asks of the modules, for one engine.
pub type EngineNotificationsCore<E> = NotificationsCore<
    <E as Engine>::Accounts,
    <E as Engine>::Organizations,
    <E as Engine>::Projects,
    IdentityOrganizationAccess<<E as Engine>::Accounts, <E as Engine>::Organizations>,
    <E as Engine>::Issues,
    <E as Engine>::PluginChoices,
    DeliveryWaker,
    SystemClock,
    UuidV7Generator<SystemClock>,
>;

pub(crate) fn notifications_core<E: Engine>(
    storage: &E,
    events: DeliveryWaker,
) -> EngineNotificationsCore<E> {
    NotificationsCore {
        accounts: storage.accounts(),
        organizations: storage.organizations(),
        access: ProjectsIssueAccess::new(
            storage.projects(),
            IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
        ),
        issues: storage.issues(),
        choices: storage.plugin_choices(),
        events,
        clock: SystemClock,
        ids: UuidV7Generator::new(SystemClock),
    }
}

fn import_target<E: Engine>(
    storage: &E,
    asking: &E,
    events: DeliveryWaker,
) -> EngineImportTarget<E> {
    let access = || IdentityOrganizationAccess::new(storage.accounts(), storage.organizations());
    ProjectImportTarget {
        accounts: storage.accounts(),
        projects: storage.projects(),
        organizations: access(),
        workflows: storage.workflows(),
        workflow_access: ProjectsWorkflowAccess::new(storage.projects(), access()),
        retirement: IssuesStatusRetirement::new(storage.issues()),
        sprints: storage.sprints(),
        versions: storage.versions(),
        issues: storage.issues(),
        // Asked while writing, so of the reserved pool, as the issues' own
        // (D46).
        issue_access: ProjectsIssueAccess::new(
            asking.projects(),
            IdentityOrganizationAccess::new(asking.accounts(), asking.organizations()),
        ),
        initial_status: WorkflowInitialStatus::new(storage.workflows()),
        statuses: WorkflowStatuses::new(storage.workflows()),
        issue_sprints: PlanningSprints::new(storage.sprints()),
        issue_versions: PlanningVersions::new(storage.versions()),
        issue_events: events.clone(),
        workflow_events: events,
        clock: SystemClock,
        ids: UuidV7Generator::new(SystemClock),
    }
}

/// What search reads of a project, over the repositories of one engine.
type EngineSearchableIssues<E> = ProjectSearchableIssues<
    <E as Engine>::Accounts,
    <E as Engine>::Projects,
    IdentityOrganizationAccess<<E as Engine>::Accounts, <E as Engine>::Organizations>,
    <E as Engine>::Workflows,
    <E as Engine>::Sprints,
    <E as Engine>::Versions,
    <E as Engine>::Issues,
>;

/// Where an imported file creates its issues and statuses (E8-5).
type EngineImportTarget<E> = ProjectImportTarget<
    <E as Engine>::Accounts,
    <E as Engine>::Projects,
    IdentityOrganizationAccess<<E as Engine>::Accounts, <E as Engine>::Organizations>,
    <E as Engine>::Workflows,
    <E as Engine>::Sprints,
    <E as Engine>::Versions,
    <E as Engine>::Issues,
    DeliveryWaker,
    DeliveryWaker,
    SystemClock,
    UuidV7Generator<SystemClock>,
>;

/// What the MCP plugin asks of the modules, for one engine.
pub type EngineMcpCore<E> = McpCore<
    <E as Engine>::Accounts,
    <E as Engine>::Projects,
    IdentityOrganizationAccess<<E as Engine>::Accounts, <E as Engine>::Organizations>,
    <E as Engine>::Workflows,
    <E as Engine>::Sprints,
    <E as Engine>::Issues,
    <E as Engine>::PluginChoices,
    DeliveryWaker,
    SystemClock,
    UuidV7Generator<SystemClock>,
>;

/// `asking` answers the questions about who may write, as in [`Ports::new`].
fn mcp_core<E: Engine>(storage: &E, asking: &E, events: DeliveryWaker) -> EngineMcpCore<E> {
    let organizations =
        |engine: &E| IdentityOrganizationAccess::new(engine.accounts(), engine.organizations());
    McpCore {
        accounts: storage.accounts(),
        projects: storage.projects(),
        organizations: organizations(storage),
        workflows: storage.workflows(),
        workflow_access: ProjectsWorkflowAccess::new(storage.projects(), organizations(storage)),
        sprints: storage.sprints(),
        planning_access: ProjectsPlanningAccess::new(storage.projects(), organizations(storage)),
        issues: storage.issues(),
        issue_access: ProjectsIssueAccess::new(asking.projects(), organizations(asking)),
        initial_status: WorkflowInitialStatus::new(storage.workflows()),
        statuses: WorkflowStatuses::new(storage.workflows()),
        issue_sprints: PlanningSprints::new(storage.sprints()),
        choices: storage.plugin_choices(),
        events,
        clock: SystemClock,
        ids: UuidV7Generator::new(SystemClock),
    }
}

/// What the AI plugin asks of the modules, for one engine.
pub type EngineAiCore<E> = AiCore<
    <E as Engine>::Accounts,
    <E as Engine>::Organizations,
    <E as Engine>::Projects,
    IdentityOrganizationAccess<<E as Engine>::Accounts, <E as Engine>::Organizations>,
    <E as Engine>::Workflows,
    <E as Engine>::Sprints,
    <E as Engine>::Issues,
    <E as Engine>::PluginChoices,
    DeliveryWaker,
    SystemClock,
    UuidV7Generator<SystemClock>,
>;

/// What the GitHub plugin asks of the modules, for one engine.
pub type EngineGitHubCore<E> = GitHubCore<
    <E as Engine>::Projects,
    IdentityOrganizationAccess<<E as Engine>::Accounts, <E as Engine>::Organizations>,
    <E as Engine>::Issues,
    <E as Engine>::PluginChoices,
>;

pub(crate) fn github_core<E: Engine>(storage: &E) -> EngineGitHubCore<E> {
    let organizations =
        || IdentityOrganizationAccess::new(storage.accounts(), storage.organizations());
    GitHubCore {
        projects: storage.projects(),
        organizations: organizations(),
        issues: storage.issues(),
        access: ProjectsIssueAccess::new(storage.projects(), organizations()),
        choices: storage.plugin_choices(),
    }
}

/// What the email plugin asks of the modules, for one engine.
pub type EngineEmailCore<E> = EmailCore<
    <E as Engine>::Accounts,
    <E as Engine>::Organizations,
    <E as Engine>::PluginChoices,
    <E as Engine>::Notifications,
    EngineNotificationsCore<E>,
    SystemClock,
>;

pub(crate) fn email_core<E: Engine>(
    storage: &E,
    bell: EngineNotificationsCore<E>,
) -> EngineEmailCore<E> {
    EmailCore {
        accounts: storage.accounts(),
        organizations: storage.organizations(),
        choices: storage.plugin_choices(),
        notifications: storage.notifications(),
        bell,
        clock: SystemClock,
    }
}

/// The implementations of the ports for one storage engine, together with
/// Argon2id, the random source of the system and its clock.
pub struct Ports<E: Engine, O> {
    accounts: E::Accounts,
    organizations: E::Organizations,
    sessions: E::Sessions,
    password_resets: E::PasswordResets,
    login_attempts: E::LoginAttempts,
    known_devices: E::KnownDevices,
    access_tokens: E::AccessTokens,
    projects: E::Projects,
    access: IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    workflows: E::Workflows,
    workflow_access: ProjectsWorkflowAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >,
    status_retirement: IssuesStatusRetirement<E::Issues>,
    issues: E::Issues,
    issue_access:
        ProjectsIssueAccess<E::Projects, IdentityOrganizationAccess<E::Accounts, E::Organizations>>,
    sprints: E::Sprints,
    versions: E::Versions,
    saved_filters: E::SavedFilters,
    project_log: E::ProjectLog,
    insights_access: ProjectsInsightsAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >,
    search_access: ProjectsSearchAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >,
    searchable_issues: EngineSearchableIssues<E>,
    import_target: EngineImportTarget<E>,
    planning_access: ProjectsPlanningAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >,
    plugin_choices: E::PluginChoices,
    project_plugin_access: ProjectsPluginAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >,
    notifications: E::Notifications,
    notifications_core: EngineNotificationsCore<E>,
    mcp_core: EngineMcpCore<E>,
    ai_connections: E::AiConnections,
    ai_core: EngineAiCore<E>,
    outside: O,
    repositories: E::GitHub,
    github_core: EngineGitHubCore<E>,
    github: GitHubSettings,
    email_preferences: E::EmailPreferences,
    email_core: EngineEmailCore<E>,
    can_send_email: bool,
    initial_status: WorkflowInitialStatus<E::Workflows>,
    workflow_status: WorkflowStatuses<E::Workflows>,
    issue_sprints: PlanningSprints<E::Sprints>,
    issue_versions: PlanningVersions<E::Versions>,
    rules: RulesOfProjects<E::Projects>,
    open_issues: OpenIssuesOfVersions<E::Issues, E::Workflows>,
    sprint_board: WorkflowSprintBoard<E::Workflows>,
    hasher: YieldingPasswordHasher<Argon2idPasswordHasher>,
    tokens: RandomSessionTokens,
    team_codes: RandomTeamCodeGenerator,
    project_codes: RandomProjectCodeGenerator,
    events: DeliveryWaker,
    clock: SystemClock,
    ids: UuidV7Generator<SystemClock>,
    write_budget: E::WriteBudget,
    health: E::Health,
}

// By hand: `Engine` does not ask its repositories for `Debug`, so the
// fields are left out.
impl<E: Engine, O> fmt::Debug for Ports<E, O> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Ports")
            .field("hasher", &self.hasher)
            .field("events", &self.events)
            .finish_non_exhaustive()
    }
}

impl<E: Engine, O: Outside> Ports<E, O> {
    /// Every repository shares the pool of `storage`, except the questions
    /// about who may write issues ([`Engine::for_writer_questions`]);
    /// publishing an event wakes `waker`.
    ///
    /// The plugins ask through `outside`. GitHub is as in
    /// [`GitHubSettings::default`]: without a key, no repository can be
    /// connected.
    pub fn new(storage: &E, waker: DeliveryWaker, outside: O) -> Self {
        Self::with_github(storage, waker, outside, GitHubSettings::default())
    }

    /// Like [`Self::new`], with what the operator decides about GitHub. Its
    /// vault also seals the keys of the AI.
    pub fn with_github(
        storage: &E,
        waker: DeliveryWaker,
        outside: O,
        github: GitHubSettings,
    ) -> Self {
        let asking = storage.for_writer_questions();
        Self {
            accounts: storage.accounts(),
            organizations: storage.organizations(),
            sessions: storage.sessions(),
            password_resets: storage.password_resets(),
            login_attempts: storage.login_attempts(),
            known_devices: storage.known_devices(),
            access_tokens: storage.access_tokens(),
            projects: storage.projects(),
            access: IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            workflows: storage.workflows(),
            workflow_access: ProjectsWorkflowAccess::new(
                storage.projects(),
                IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            ),
            status_retirement: IssuesStatusRetirement::new(storage.issues()),
            issues: storage.issues(),
            // Permission questions use the reserved pool: create and edit
            // ask again while holding the writers' copy, and saves waiting
            // for that copy may occupy every connection in the main pool
            // (D46).
            issue_access: ProjectsIssueAccess::new(
                asking.projects(),
                IdentityOrganizationAccess::new(asking.accounts(), asking.organizations()),
            ),
            sprints: storage.sprints(),
            versions: storage.versions(),
            saved_filters: storage.saved_filters(),
            project_log: storage.project_log(),
            insights_access: ProjectsInsightsAccess::new(
                storage.projects(),
                IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            ),
            search_access: ProjectsSearchAccess::new(
                storage.projects(),
                IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            ),
            searchable_issues: ProjectSearchableIssues {
                accounts: storage.accounts(),
                projects: storage.projects(),
                organizations: IdentityOrganizationAccess::new(
                    storage.accounts(),
                    storage.organizations(),
                ),
                workflows: storage.workflows(),
                sprints: storage.sprints(),
                versions: storage.versions(),
                issues: storage.issues(),
            },
            import_target: import_target(storage, &asking, waker.clone()),
            planning_access: ProjectsPlanningAccess::new(
                storage.projects(),
                IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            ),
            plugin_choices: storage.plugin_choices(),
            project_plugin_access: ProjectsPluginAccess::new(
                storage.projects(),
                IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            ),
            notifications: storage.notifications(),
            notifications_core: notifications_core(storage, waker.clone()),
            mcp_core: mcp_core(storage, &asking, waker.clone()),
            ai_connections: storage.ai_connections(),
            ai_core: AiCore {
                organizations: storage.organizations(),
                projects: mcp_core(storage, &asking, waker.clone()),
            },
            outside,
            repositories: storage.github(),
            github_core: github_core(storage),
            github,
            email_preferences: storage.email_preferences(),
            email_core: email_core(storage, notifications_core(storage, waker.clone())),
            can_send_email: false,
            initial_status: WorkflowInitialStatus::new(storage.workflows()),
            workflow_status: WorkflowStatuses::new(storage.workflows()),
            issue_sprints: PlanningSprints::new(storage.sprints()),
            issue_versions: PlanningVersions::new(storage.versions()),
            rules: RulesOfProjects::new(storage.projects()),
            open_issues: OpenIssuesOfVersions::new(storage.issues(), storage.workflows()),
            sprint_board: WorkflowSprintBoard::new(storage.workflows()),
            hasher: YieldingPasswordHasher::new(Argon2idPasswordHasher::default()),
            tokens: RandomSessionTokens,
            team_codes: RandomTeamCodeGenerator,
            project_codes: RandomProjectCodeGenerator,
            events: waker,
            clock: SystemClock,
            ids: UuidV7Generator::new(SystemClock),
            write_budget: storage.write_budget(),
            health: storage.health(),
        }
    }

    /// Whether the installation has a mail server ([`crate::spawn_email`]),
    /// for people to know. Unless told, it has none.
    #[must_use]
    pub fn sending_email(mut self, can_send: bool) -> Self {
        self.can_send_email = can_send;
        self
    }
}

impl<E: Engine, O: Outside> IdentityPorts for Ports<E, O> {
    type Health = E::Health;
    type Accounts = E::Accounts;
    type Organizations = E::Organizations;
    type Sessions = E::Sessions;
    type PasswordResets = E::PasswordResets;
    type LoginAttempts = E::LoginAttempts;
    type KnownDevices = E::KnownDevices;
    type AccessTokens = E::AccessTokens;
    type Hasher = YieldingPasswordHasher<Argon2idPasswordHasher>;
    type Tokens = RandomSessionTokens;
    type TeamCodes = RandomTeamCodeGenerator;
    type Events = DeliveryWaker;
    type Clock = SystemClock;
    type Ids = UuidV7Generator<SystemClock>;
    type WriteBudget = E::WriteBudget;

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

impl<E: Engine, O: Outside> ProjectPorts for Ports<E, O> {
    type Projects = E::Projects;
    type Access = IdentityOrganizationAccess<E::Accounts, E::Organizations>;
    type ProjectEvents = DeliveryWaker;
    type ProjectCodes = RandomProjectCodeGenerator;

    fn projects(&self) -> &Self::Projects {
        &self.projects
    }
    fn organization_access(&self) -> &Self::Access {
        &self.access
    }
    fn project_events(&self) -> &Self::ProjectEvents {
        &self.events
    }
    fn project_codes(&self) -> &Self::ProjectCodes {
        &self.project_codes
    }
}

impl<E: Engine, O: Outside> WorkflowPorts for Ports<E, O> {
    type Workflows = E::Workflows;
    type WorkflowAccess = ProjectsWorkflowAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >;
    type StatusRetirement = IssuesStatusRetirement<E::Issues>;
    type WorkflowEvents = DeliveryWaker;
    type ActiveSprints = PlanningSprints<E::Sprints>;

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
        &self.events
    }
    fn active_sprints(&self) -> &Self::ActiveSprints {
        &self.issue_sprints
    }
}

impl<E: Engine, O: Outside> IssuePorts for Ports<E, O> {
    type Issues = E::Issues;
    type IssueAccess =
        ProjectsIssueAccess<E::Projects, IdentityOrganizationAccess<E::Accounts, E::Organizations>>;
    type InitialStatus = WorkflowInitialStatus<E::Workflows>;
    type WorkflowStatus = WorkflowStatuses<E::Workflows>;
    type IssueSprints = PlanningSprints<E::Sprints>;
    type IssueVersions = PlanningVersions<E::Versions>;
    type IssueRules = RulesOfProjects<E::Projects>;
    type IssueEvents = DeliveryWaker;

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
        &self.events
    }
}

impl<E: Engine, O: Outside> PlanningPorts for Ports<E, O> {
    type Sprints = E::Sprints;
    type Versions = E::Versions;
    type PlanningAccess = ProjectsPlanningAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >;
    type PlanningRules = RulesOfProjects<E::Projects>;
    type OpenIssues = OpenIssuesOfVersions<E::Issues, E::Workflows>;
    type SprintBoard = WorkflowSprintBoard<E::Workflows>;
    type PlanningEvents = DeliveryWaker;
    type VersionEvents = DeliveryWaker;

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
        &self.events
    }
    fn version_events(&self) -> &Self::VersionEvents {
        &self.events
    }
}

impl<E: Engine, O: Outside> SearchPorts for Ports<E, O> {
    type SavedFilters = E::SavedFilters;
    type SearchAccess = ProjectsSearchAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >;
    type SearchableIssues = EngineSearchableIssues<E>;
    type FilterEvents = DeliveryWaker;
    type ImportTarget = EngineImportTarget<E>;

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
        &self.events
    }
    fn import_target(&self) -> &Self::ImportTarget {
        &self.import_target
    }
}

impl<E: Engine, O: Outside> InsightsPorts for Ports<E, O> {
    type ProjectLog = E::ProjectLog;
    type InsightsAccess = ProjectsInsightsAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >;

    fn project_log(&self) -> &Self::ProjectLog {
        &self.project_log
    }
    fn insights_access(&self) -> &Self::InsightsAccess {
        &self.insights_access
    }
}

impl<E: Engine, O: Outside> PluginPorts for Ports<E, O> {
    type PluginChoices = E::PluginChoices;
    type PluginAccess = IdentityOrganizationAccess<E::Accounts, E::Organizations>;
    type PluginPrograms = O::Programs;
    type ProjectPluginAccess = ProjectsPluginAccess<
        E::Projects,
        IdentityOrganizationAccess<E::Accounts, E::Organizations>,
    >;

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
        self.outside.programs()
    }
}

impl<E: Engine, O: Outside> NotificationPorts for Ports<E, O> {
    type Notifications = E::Notifications;
    type NotificationsCore = EngineNotificationsCore<E>;

    fn notifications(&self) -> &Self::Notifications {
        &self.notifications
    }
    fn notifications_core(&self) -> &Self::NotificationsCore {
        &self.notifications_core
    }
}

impl<E: Engine, O: Outside> McpPorts for Ports<E, O> {
    type McpCore = EngineMcpCore<E>;

    fn mcp_core(&self) -> &Self::McpCore {
        &self.mcp_core
    }
}

impl<E: Engine, O: Outside> AiPorts for Ports<E, O> {
    type AiConnections = E::AiConnections;
    type AiCore = EngineAiCore<E>;
    type AiProvider = O::Ai;
    type KeyVault = SecretVault;

    fn ai_connections(&self) -> &Self::AiConnections {
        &self.ai_connections
    }
    fn ai_core(&self) -> &Self::AiCore {
        &self.ai_core
    }
    fn ai_provider(&self) -> &Self::AiProvider {
        self.outside.ai()
    }
    fn key_vault(&self) -> &Self::KeyVault {
        &self.github.vault
    }
}

impl<E: Engine, O: Outside> GitHubPorts for Ports<E, O> {
    type Repositories = E::GitHub;
    type GitHubCore = EngineGitHubCore<E>;
    type GitHub = O::GitHub;
    type Vault = SecretVault;

    fn repositories(&self) -> &Self::Repositories {
        &self.repositories
    }
    fn github_core(&self) -> &Self::GitHubCore {
        &self.github_core
    }
    fn github(&self) -> &Self::GitHub {
        self.outside.github()
    }
    fn vault(&self) -> &Self::Vault {
        &self.github.vault
    }
    fn github_every(&self) -> Duration {
        self.github.every
    }
}

impl<E: Engine, O: Outside> EmailPorts for Ports<E, O> {
    type EmailPreferences = E::EmailPreferences;
    type EmailCore = EngineEmailCore<E>;

    fn email_preferences(&self) -> &Self::EmailPreferences {
        &self.email_preferences
    }
    fn email_core(&self) -> &Self::EmailCore {
        &self.email_core
    }
    fn can_send_email(&self) -> bool {
        self.can_send_email
    }
}
