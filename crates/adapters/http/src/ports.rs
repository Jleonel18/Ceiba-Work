use std::time::Duration;

use ceiba_ai::application::ports::{AiProvider, ConnectionStore, Core as AiCore, KeyVault};
use ceiba_email::application::ports::{Core as EmailCore, PreferenceRepository};
use ceiba_github::application::ports::{Core as GitHubCore, GitHub, RepositoryStore, TokenVault};
use ceiba_identity::application::ports::{
    AccessTokenRepository, AccountRepository, EventPublisher, KnownDeviceRepository,
    LoginAttemptRepository, OrganizationRepository, PasswordHasher, PasswordResetRepository,
    SessionRepository, SessionTokens, TeamCodeGenerator,
};
use ceiba_insights::application::ports::{ProjectAccess as InsightsAccess, ProjectLog};
use ceiba_issues::application::ports::{
    EventPublisher as IssueEventPublisher, InitialStatus, IssueRepository, PlanningSprint,
    PlanningVersion, ProjectAccess as IssueAccess, ProjectRules as IssueRules, WorkflowStatus,
};
use ceiba_kernel::{Clock, IdGenerator, StorageHealth, WriteBudget};
use ceiba_mcp::application::ports::Core as McpCore;
use ceiba_notifications::application::ports::{Core as NotificationsCore, NotificationRepository};
use ceiba_planning::application::ports::{
    EventPublisher as PlanningEventPublisher, OpenIssues, ProjectAccess as PlanningAccess,
    ProjectRules as PlanningRules, SprintBoard, SprintRepository, VersionEventPublisher,
    VersionRepository,
};
use ceiba_plugins::application::ports::{
    PluginAccess, PluginChoiceRepository, PluginPrograms, ProjectPluginAccess,
};
use ceiba_projects::application::ports::{
    EventPublisher as ProjectEventPublisher, OrganizationAccess, ProjectCodeGenerator,
    ProjectRepository,
};
use ceiba_search::application::ports::{
    FilterEventPublisher, ImportTarget, ProjectAccess as SearchAccess, SavedFilterRepository,
    SearchableIssues,
};
use ceiba_workflow::application::ports::{
    ActiveSprints, EventPublisher as WorkflowEventPublisher, ProjectAccess, StatusRetirement,
    WorkflowRepository,
};

/// The implementations of the identity ports the adapter calls the use
/// cases with.
///
/// The ports return `impl Future + Send`, so they cannot be trait objects;
/// the adapter is generic over this one bundle instead of over each port.
/// The composition root implements it with PostgreSQL and the security
/// adapters, and the scenarios with the in-memory adapters and test doubles.
///
/// Every implementation must be `Send + Sync`: a request runs on whichever
/// thread of the runtime is free, and many requests share them.
pub trait IdentityPorts: Send + Sync + 'static {
    type Health: StorageHealth + Send + Sync;
    type Accounts: AccountRepository + Send + Sync;
    type Organizations: OrganizationRepository + Send + Sync;
    type Sessions: SessionRepository + Send + Sync;
    type PasswordResets: PasswordResetRepository + Send + Sync;
    type LoginAttempts: LoginAttemptRepository + Send + Sync;
    type KnownDevices: KnownDeviceRepository + Send + Sync;
    type AccessTokens: AccessTokenRepository + Send + Sync;
    type Hasher: PasswordHasher + Send + Sync;
    type Tokens: SessionTokens + Send + Sync;
    type TeamCodes: TeamCodeGenerator + Send + Sync;
    type Events: EventPublisher + Send + Sync;
    type Clock: Clock + Send + Sync;
    type Ids: IdGenerator + Send + Sync;
    /// The budget of writes of each account (D51), shared by every instance.
    type WriteBudget: WriteBudget + Send + Sync;

    /// Storage health used by the readiness probe (D65).
    fn health(&self) -> &Self::Health;
    fn accounts(&self) -> &Self::Accounts;
    fn organizations(&self) -> &Self::Organizations;
    fn sessions(&self) -> &Self::Sessions;
    fn password_resets(&self) -> &Self::PasswordResets;
    fn login_attempts(&self) -> &Self::LoginAttempts;
    fn known_devices(&self) -> &Self::KnownDevices;
    fn access_tokens(&self) -> &Self::AccessTokens;
    fn hasher(&self) -> &Self::Hasher;
    fn tokens(&self) -> &Self::Tokens;
    fn team_codes(&self) -> &Self::TeamCodes;
    fn events(&self) -> &Self::Events;
    fn clock(&self) -> &Self::Clock;
    fn ids(&self) -> &Self::Ids;
    fn write_budget(&self) -> &Self::WriteBudget;
}

/// The implementations of the ports of the projects module (D30), on top
/// of [`IdentityPorts`].
///
/// It extends the identity bundle instead of being a second one the router
/// is generic over: the session cookie is checked with identity's ports on
/// every request, and the clock and the identifier generator are the same
/// kernel ports for every module, so one bundle carries them once and every
/// handler keeps a single type parameter. The composition root implements
/// both traits on one type; the scenarios do the same.
///
/// `OrganizationAccess` is where the two modules meet: projects never
/// imports identity, so the composition root plugs in the bridge of
/// `ceiba-integration` over identity's repositories.
pub trait ProjectPorts: IdentityPorts {
    type Projects: ProjectRepository + Send + Sync;
    type Access: OrganizationAccess + Send + Sync;
    type ProjectEvents: ProjectEventPublisher + Send + Sync;
    type ProjectCodes: ProjectCodeGenerator + Send + Sync;

    fn projects(&self) -> &Self::Projects;
    fn organization_access(&self) -> &Self::Access;
    fn project_events(&self) -> &Self::ProjectEvents;
    fn project_codes(&self) -> &Self::ProjectCodes;
}

/// The implementations of the ports of the workflow module (D38), on top of
/// [`ProjectPorts`], for the same reason that one extends
/// [`IdentityPorts`]: one bundle, one type parameter per handler.
///
/// `ProjectAccess` is where workflow meets projects: the composition root
/// plugs in the bridge of `ceiba-integration` over projects' repositories.
///
/// `StatusRetirement` is where workflow meets issues: once a status is
/// marked as retiring, the bridge of `ceiba-integration` asks issues to
/// retire it for that mark if it has no issues (D42).
pub trait WorkflowPorts: ProjectPorts {
    type Workflows: WorkflowRepository + Send + Sync;
    type WorkflowAccess: ProjectAccess + Send + Sync;
    type StatusRetirement: StatusRetirement + Send + Sync;
    type WorkflowEvents: WorkflowEventPublisher + Send + Sync;
    /// Whether a project has an active sprint, asked before its board is
    /// made continuous (E5-3, D100).
    type ActiveSprints: ActiveSprints + Send + Sync;

    fn workflows(&self) -> &Self::Workflows;
    fn workflow_access(&self) -> &Self::WorkflowAccess;
    fn status_retirement(&self) -> &Self::StatusRetirement;
    fn workflow_events(&self) -> &Self::WorkflowEvents;
    fn active_sprints(&self) -> &Self::ActiveSprints;
}

/// The implementations of the ports of the issues module (D43), on top of
/// [`WorkflowPorts`], for the same reason: one bundle, one type parameter
/// per handler.
///
/// `IssueAccess`, `InitialStatus` and `WorkflowStatus` are where issues
/// meets projects and workflow: the composition root plugs in the bridges of
/// `ceiba-integration` over their repositories.
pub trait IssuePorts: WorkflowPorts {
    type Issues: IssueRepository + Send + Sync;
    type IssueAccess: IssueAccess + Send + Sync;
    type InitialStatus: InitialStatus + Send + Sync;
    /// What a status is in the workflow, before an issue moves to it (D47).
    type WorkflowStatus: WorkflowStatus + Send + Sync;
    /// What a sprint is in the planning, before an issue goes to it (D55).
    type IssueSprints: PlanningSprint + Send + Sync;
    /// What a version is in the planning, before an issue goes to it (D84).
    type IssueVersions: PlanningVersion + Send + Sync;
    /// The rules of the project about its subtasks (D86).
    type IssueRules: IssueRules + Send + Sync;
    type IssueEvents: IssueEventPublisher + Send + Sync;

    fn issues(&self) -> &Self::Issues;
    fn issue_access(&self) -> &Self::IssueAccess;
    fn initial_status(&self) -> &Self::InitialStatus;
    fn workflow_status(&self) -> &Self::WorkflowStatus;
    fn issue_sprints(&self) -> &Self::IssueSprints;
    fn issue_versions(&self) -> &Self::IssueVersions;
    fn issue_rules(&self) -> &Self::IssueRules;
    fn issue_events(&self) -> &Self::IssueEvents;
}

/// The implementations of planning's ports (E6-1), on top of [`IssuePorts`].
/// Its access bridge is the only place planning meets project permissions.
pub trait PlanningPorts: IssuePorts {
    type Sprints: SprintRepository + Send + Sync;
    type Versions: VersionRepository + Send + Sync;
    type PlanningAccess: PlanningAccess + Send + Sync;
    /// The rules of the project about its planning (D86).
    type PlanningRules: PlanningRules + Send + Sync;
    /// Whether a version has open issues, for one of those rules.
    type OpenIssues: OpenIssues + Send + Sync;
    /// Whether the board takes sprints, before one starts (E5-3, D100).
    type SprintBoard: SprintBoard + Send + Sync;
    /// Wakes the subscribers of the log, such as the reaction of issues to
    /// a closed sprint (E6-3, D56).
    type PlanningEvents: PlanningEventPublisher + Send + Sync;
    /// The same for a released version (E7-1, D84).
    type VersionEvents: VersionEventPublisher + Send + Sync;

    fn sprints(&self) -> &Self::Sprints;
    fn versions(&self) -> &Self::Versions;
    fn planning_access(&self) -> &Self::PlanningAccess;
    fn planning_rules(&self) -> &Self::PlanningRules;
    fn open_issues(&self) -> &Self::OpenIssues;
    fn sprint_board(&self) -> &Self::SprintBoard;
    fn planning_events(&self) -> &Self::PlanningEvents;
    fn version_events(&self) -> &Self::VersionEvents;
}

/// The implementations of the ports of the search module (E8-1, E8-2), on
/// top of [`PlanningPorts`].
pub trait SearchPorts: PlanningPorts {
    type SavedFilters: SavedFilterRepository + Send + Sync;
    type SearchAccess: SearchAccess + Send + Sync;
    type SearchableIssues: SearchableIssues + Send + Sync;
    type FilterEvents: FilterEventPublisher + Send + Sync;
    /// Where the issues of an imported file go (E8-5).
    type ImportTarget: ImportTarget + Send + Sync;

    fn saved_filters(&self) -> &Self::SavedFilters;
    fn search_access(&self) -> &Self::SearchAccess;
    fn searchable_issues(&self) -> &Self::SearchableIssues;
    fn filter_events(&self) -> &Self::FilterEvents;
    fn import_target(&self) -> &Self::ImportTarget;
}

/// The implementations of the ports of the insights module (E10-2), on top
/// of [`PlanningPorts`].
pub trait InsightsPorts: PlanningPorts {
    type ProjectLog: ProjectLog + Send + Sync;
    type InsightsAccess: InsightsAccess + Send + Sync;

    fn project_log(&self) -> &Self::ProjectLog;
    fn insights_access(&self) -> &Self::InsightsAccess;
}

/// The implementations of the ports of the plugins module (E11-4), on top
/// of [`PlanningPorts`].
pub trait PluginPorts: PlanningPorts {
    type PluginChoices: PluginChoiceRepository + Send + Sync;
    type PluginAccess: PluginAccess + Send + Sync;
    type ProjectPluginAccess: ProjectPluginAccess + Send + Sync;
    type PluginPrograms: PluginPrograms + Send + Sync;

    fn plugin_choices(&self) -> &Self::PluginChoices;
    fn plugin_access(&self) -> &Self::PluginAccess;
    /// Who turns them on and off in a project (E11-3).
    fn project_plugin_access(&self) -> &Self::ProjectPluginAccess;
    /// The programs of those that are downloaded (E11-5).
    fn plugin_programs(&self) -> &Self::PluginPrograms;
}

/// The implementations of the ports of the notifications plugin (E9-2), on
/// top of [`PluginPorts`]. Its core is where it meets the modules.
pub trait NotificationPorts: PluginPorts {
    type Notifications: NotificationRepository + Send + Sync;
    type NotificationsCore: NotificationsCore + Send + Sync;

    fn notifications(&self) -> &Self::Notifications;
    fn notifications_core(&self) -> &Self::NotificationsCore;
}

/// The port the MCP plugin's endpoint calls it with (E14-7).
pub trait McpPorts: NotificationPorts {
    type McpCore: McpCore + Send + Sync;

    fn mcp_core(&self) -> &Self::McpCore;
}

/// The ports of the AI plugin (E14).
pub trait AiPorts: McpPorts {
    type AiConnections: ConnectionStore + Send + Sync;
    type AiCore: AiCore + Send + Sync;
    type AiProvider: AiProvider + Send + Sync;
    type KeyVault: KeyVault + Send + Sync;

    fn ai_connections(&self) -> &Self::AiConnections;
    fn ai_core(&self) -> &Self::AiCore;
    fn ai_provider(&self) -> &Self::AiProvider;
    fn key_vault(&self) -> &Self::KeyVault;
}

/// The ports of the GitHub plugin (E12).
pub trait GitHubPorts: AiPorts {
    type Repositories: RepositoryStore + Send + Sync;
    type GitHubCore: GitHubCore + Send + Sync;
    type GitHub: GitHub + Send + Sync;
    type Vault: TokenVault + Send + Sync;

    fn repositories(&self) -> &Self::Repositories;
    fn github_core(&self) -> &Self::GitHubCore;
    fn github(&self) -> &Self::GitHub;
    fn vault(&self) -> &Self::Vault;
    /// How often GitHub is asked for each repository.
    fn github_every(&self) -> Duration;
}

/// The ports of the email plugin (E15).
pub trait EmailPorts: GitHubPorts + SearchPorts + InsightsPorts {
    type EmailPreferences: PreferenceRepository + Send + Sync;
    type EmailCore: EmailCore + Send + Sync;

    fn email_preferences(&self) -> &Self::EmailPreferences;
    fn email_core(&self) -> &Self::EmailCore;
    /// Whether the installation has a mail server to send with.
    fn can_send_email(&self) -> bool;
}
