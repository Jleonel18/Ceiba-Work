use ceiba_ai::application::ports::ConnectionStore;
use ceiba_email::application::ports::PreferenceRepository;
use ceiba_github::application::ports::RepositoryStore;
use ceiba_identity::application::ports::{
    AccessTokenRepository, AccountRepository, KnownDeviceRepository, LoginAttemptRepository,
    OrganizationRepository, PasswordResetRepository, SessionRepository,
};
use ceiba_identity::domain::IdentityEvent;
use ceiba_insights::application::ports::ProjectLog;
use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::EventInbox as EventInboxPort;
use ceiba_notifications::application::ports::NotificationRepository;
use ceiba_planning::application::ports::{SprintRepository, VersionRepository};
use ceiba_planning::domain::{SprintEvent, VersionEvent};
use ceiba_plugins::application::ports::PluginChoiceRepository;
use ceiba_projects::application::ports::ProjectRepository;
use ceiba_projects::domain::ProjectEvent;
use ceiba_search::application::ports::SavedFilterRepository;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::WorkflowEvent;

/// What the shared wiring needs from a storage engine.
///
/// The bounds are those of `ceiba-http`'s port bundles (`Send + Sync`, and
/// `'static` for the bundle) and of the delivery task (`Send + 'static`):
/// nothing is cloned, so nothing has to be `Clone`.
pub trait Engine: Send + Sync + 'static {
    type Accounts: AccountRepository + Send + Sync + 'static;
    type Organizations: OrganizationRepository + Send + Sync + 'static;
    type Sessions: SessionRepository + Send + Sync + 'static;
    type PasswordResets: PasswordResetRepository + Send + Sync + 'static;
    type LoginAttempts: LoginAttemptRepository + Send + Sync + 'static;
    type KnownDevices: KnownDeviceRepository + Send + Sync + 'static;
    type AccessTokens: AccessTokenRepository + Send + Sync + 'static;
    type Projects: ProjectRepository + Send + Sync + 'static;
    type Workflows: WorkflowRepository + Send + Sync + 'static;
    type Issues: IssueRepository + Send + Sync + 'static;
    type Sprints: SprintRepository + Send + Sync + 'static;
    type Versions: VersionRepository + Send + Sync + 'static;
    type ProjectLog: ProjectLog + Send + Sync + 'static;
    type SavedFilters: SavedFilterRepository + Send + Sync + 'static;
    type PluginChoices: PluginChoiceRepository + Send + Sync + 'static;
    type Notifications: NotificationRepository + Send + Sync + 'static;
    type EmailPreferences: PreferenceRepository + Send + Sync + 'static;
    type AiConnections: ConnectionStore + Send + Sync + 'static;
    type GitHub: RepositoryStore + Send + Sync + 'static;
    type WriteBudget: ceiba_kernel::WriteBudget + Send + Sync + 'static;
    type Health: ceiba_kernel::StorageHealth + Send + Sync + 'static;
    type Inbox: EventInboxPort<IdentityEvent>
        + EventInboxPort<ProjectEvent>
        + EventInboxPort<WorkflowEvent>
        + EventInboxPort<SprintEvent>
        + EventInboxPort<VersionEvent>
        + EventInboxPort<IssueEvent>
        + Send
        + Sync
        + 'static;

    fn accounts(&self) -> Self::Accounts;
    fn organizations(&self) -> Self::Organizations;
    fn sessions(&self) -> Self::Sessions;
    fn password_resets(&self) -> Self::PasswordResets;
    fn login_attempts(&self) -> Self::LoginAttempts;
    fn known_devices(&self) -> Self::KnownDevices;
    fn access_tokens(&self) -> Self::AccessTokens;
    fn projects(&self) -> Self::Projects;
    fn workflows(&self) -> Self::Workflows;
    fn issues(&self) -> Self::Issues;
    fn sprints(&self) -> Self::Sprints;
    fn versions(&self) -> Self::Versions;
    fn project_log(&self) -> Self::ProjectLog;
    fn saved_filters(&self) -> Self::SavedFilters;
    fn plugin_choices(&self) -> Self::PluginChoices;
    fn notifications(&self) -> Self::Notifications;
    fn email_preferences(&self) -> Self::EmailPreferences;
    fn ai_connections(&self) -> Self::AiConnections;
    fn github(&self) -> Self::GitHub;
    fn write_budget(&self) -> Self::WriteBudget;
    fn health(&self) -> Self::Health;
    fn event_inbox(&self) -> Self::Inbox;

    /// Returns storage that uses the capacity reserved for writer questions
    /// (D46), without changing which database it reads.
    fn for_writer_questions(&self) -> Self;
}

#[cfg(feature = "postgres")]
impl Engine for ceiba_storage_sql::postgres::PostgresStorage {
    type Accounts = ceiba_storage_sql::postgres::PostgresAccountRepository;
    type Organizations = ceiba_storage_sql::postgres::PostgresOrganizationRepository;
    type Sessions = ceiba_storage_sql::postgres::PostgresSessionRepository;
    type PasswordResets = ceiba_storage_sql::postgres::PostgresPasswordResetRepository;
    type LoginAttempts = ceiba_storage_sql::postgres::PostgresLoginAttemptRepository;
    type KnownDevices = ceiba_storage_sql::postgres::PostgresKnownDeviceRepository;
    type AccessTokens = ceiba_storage_sql::postgres::PostgresAccessTokenRepository;
    type Projects = ceiba_storage_sql::postgres::PostgresProjectRepository;
    type Workflows = ceiba_storage_sql::postgres::PostgresWorkflowRepository;
    type Issues = ceiba_storage_sql::postgres::PostgresIssueRepository;
    type Sprints = ceiba_storage_sql::postgres::PostgresSprintRepository;
    type Versions = ceiba_storage_sql::postgres::PostgresVersionRepository;
    type ProjectLog = ceiba_storage_sql::postgres::PostgresProjectLog;
    type SavedFilters = ceiba_storage_sql::postgres::PostgresSavedFilterRepository;
    type PluginChoices = ceiba_storage_sql::postgres::PostgresPluginChoiceRepository;
    type Notifications = ceiba_storage_sql::postgres::PostgresNotificationRepository;
    type EmailPreferences = ceiba_storage_sql::postgres::PostgresPreferenceRepository;
    type AiConnections = ceiba_storage_sql::postgres::PostgresAiConnectionStore;
    type GitHub = ceiba_storage_sql::postgres::PostgresGitHubStore;
    type WriteBudget = ceiba_storage_sql::postgres::PostgresWriteBudget;
    type Health = ceiba_storage_sql::postgres::PostgresStorageHealth;
    type Inbox = ceiba_storage_sql::postgres::PostgresEventInbox;

    fn accounts(&self) -> Self::Accounts {
        ceiba_storage_sql::postgres::PostgresStorage::accounts(self)
    }

    fn organizations(&self) -> Self::Organizations {
        ceiba_storage_sql::postgres::PostgresStorage::organizations(self)
    }

    fn sessions(&self) -> Self::Sessions {
        ceiba_storage_sql::postgres::PostgresStorage::sessions(self)
    }

    fn password_resets(&self) -> Self::PasswordResets {
        ceiba_storage_sql::postgres::PostgresStorage::password_resets(self)
    }

    fn login_attempts(&self) -> Self::LoginAttempts {
        ceiba_storage_sql::postgres::PostgresStorage::login_attempts(self)
    }

    fn known_devices(&self) -> Self::KnownDevices {
        ceiba_storage_sql::postgres::PostgresStorage::known_devices(self)
    }

    fn access_tokens(&self) -> Self::AccessTokens {
        ceiba_storage_sql::postgres::PostgresStorage::access_tokens(self)
    }

    fn projects(&self) -> Self::Projects {
        ceiba_storage_sql::postgres::PostgresStorage::projects(self)
    }

    fn workflows(&self) -> Self::Workflows {
        ceiba_storage_sql::postgres::PostgresStorage::workflows(self)
    }

    fn issues(&self) -> Self::Issues {
        ceiba_storage_sql::postgres::PostgresStorage::issues(self)
    }

    fn sprints(&self) -> Self::Sprints {
        ceiba_storage_sql::postgres::PostgresStorage::sprints(self)
    }
    fn versions(&self) -> Self::Versions {
        ceiba_storage_sql::postgres::PostgresStorage::versions(self)
    }

    fn project_log(&self) -> Self::ProjectLog {
        ceiba_storage_sql::postgres::PostgresStorage::project_log(self)
    }

    fn saved_filters(&self) -> Self::SavedFilters {
        ceiba_storage_sql::postgres::PostgresStorage::saved_filters(self)
    }

    fn plugin_choices(&self) -> Self::PluginChoices {
        ceiba_storage_sql::postgres::PostgresStorage::plugin_choices(self)
    }

    fn notifications(&self) -> Self::Notifications {
        ceiba_storage_sql::postgres::PostgresStorage::notifications(self)
    }

    fn email_preferences(&self) -> Self::EmailPreferences {
        ceiba_storage_sql::postgres::PostgresStorage::email_preferences(self)
    }

    fn ai_connections(&self) -> Self::AiConnections {
        ceiba_storage_sql::postgres::PostgresStorage::ai_connections(self)
    }

    fn github(&self) -> Self::GitHub {
        ceiba_storage_sql::postgres::PostgresStorage::github(self)
    }

    fn write_budget(&self) -> Self::WriteBudget {
        ceiba_storage_sql::postgres::PostgresStorage::write_budget(self)
    }

    fn health(&self) -> Self::Health {
        ceiba_storage_sql::postgres::PostgresStorage::health(self)
    }

    fn event_inbox(&self) -> Self::Inbox {
        ceiba_storage_sql::postgres::PostgresStorage::event_inbox(self)
    }

    fn for_writer_questions(&self) -> Self {
        ceiba_storage_sql::postgres::PostgresStorage::for_writer_questions(self)
    }
}

#[cfg(feature = "sqlite")]
impl Engine for ceiba_storage_sql::sqlite::SqliteStorage {
    type Accounts = ceiba_storage_sql::sqlite::SqliteAccountRepository;
    type Organizations = ceiba_storage_sql::sqlite::SqliteOrganizationRepository;
    type Sessions = ceiba_storage_sql::sqlite::SqliteSessionRepository;
    type PasswordResets = ceiba_storage_sql::sqlite::SqlitePasswordResetRepository;
    type LoginAttempts = ceiba_storage_sql::sqlite::SqliteLoginAttemptRepository;
    type KnownDevices = ceiba_storage_sql::sqlite::SqliteKnownDeviceRepository;
    type AccessTokens = ceiba_storage_sql::sqlite::SqliteAccessTokenRepository;
    type Projects = ceiba_storage_sql::sqlite::SqliteProjectRepository;
    type Workflows = ceiba_storage_sql::sqlite::SqliteWorkflowRepository;
    type Issues = ceiba_storage_sql::sqlite::SqliteIssueRepository;
    type Sprints = ceiba_storage_sql::sqlite::SqliteSprintRepository;
    type Versions = ceiba_storage_sql::sqlite::SqliteVersionRepository;
    type ProjectLog = ceiba_storage_sql::sqlite::SqliteProjectLog;
    type SavedFilters = ceiba_storage_sql::sqlite::SqliteSavedFilterRepository;
    type PluginChoices = ceiba_storage_sql::sqlite::SqlitePluginChoiceRepository;
    type Notifications = ceiba_storage_sql::sqlite::SqliteNotificationRepository;
    type EmailPreferences = ceiba_storage_sql::sqlite::SqlitePreferenceRepository;
    type AiConnections = ceiba_storage_sql::sqlite::SqliteAiConnectionStore;
    type GitHub = ceiba_storage_sql::sqlite::SqliteGitHubStore;
    type WriteBudget = ceiba_storage_sql::sqlite::SqliteWriteBudget;
    type Health = ceiba_storage_sql::sqlite::SqliteStorageHealth;
    type Inbox = ceiba_storage_sql::sqlite::SqliteEventInbox;

    fn accounts(&self) -> Self::Accounts {
        ceiba_storage_sql::sqlite::SqliteStorage::accounts(self)
    }

    fn organizations(&self) -> Self::Organizations {
        ceiba_storage_sql::sqlite::SqliteStorage::organizations(self)
    }

    fn sessions(&self) -> Self::Sessions {
        ceiba_storage_sql::sqlite::SqliteStorage::sessions(self)
    }

    fn password_resets(&self) -> Self::PasswordResets {
        ceiba_storage_sql::sqlite::SqliteStorage::password_resets(self)
    }

    fn login_attempts(&self) -> Self::LoginAttempts {
        ceiba_storage_sql::sqlite::SqliteStorage::login_attempts(self)
    }

    fn known_devices(&self) -> Self::KnownDevices {
        ceiba_storage_sql::sqlite::SqliteStorage::known_devices(self)
    }

    fn access_tokens(&self) -> Self::AccessTokens {
        ceiba_storage_sql::sqlite::SqliteStorage::access_tokens(self)
    }

    fn projects(&self) -> Self::Projects {
        ceiba_storage_sql::sqlite::SqliteStorage::projects(self)
    }

    fn workflows(&self) -> Self::Workflows {
        ceiba_storage_sql::sqlite::SqliteStorage::workflows(self)
    }

    fn issues(&self) -> Self::Issues {
        ceiba_storage_sql::sqlite::SqliteStorage::issues(self)
    }

    fn sprints(&self) -> Self::Sprints {
        ceiba_storage_sql::sqlite::SqliteStorage::sprints(self)
    }
    fn versions(&self) -> Self::Versions {
        ceiba_storage_sql::sqlite::SqliteStorage::versions(self)
    }

    fn project_log(&self) -> Self::ProjectLog {
        ceiba_storage_sql::sqlite::SqliteStorage::project_log(self)
    }

    fn saved_filters(&self) -> Self::SavedFilters {
        ceiba_storage_sql::sqlite::SqliteStorage::saved_filters(self)
    }

    fn plugin_choices(&self) -> Self::PluginChoices {
        ceiba_storage_sql::sqlite::SqliteStorage::plugin_choices(self)
    }

    fn notifications(&self) -> Self::Notifications {
        ceiba_storage_sql::sqlite::SqliteStorage::notifications(self)
    }

    fn email_preferences(&self) -> Self::EmailPreferences {
        ceiba_storage_sql::sqlite::SqliteStorage::email_preferences(self)
    }

    fn ai_connections(&self) -> Self::AiConnections {
        ceiba_storage_sql::sqlite::SqliteStorage::ai_connections(self)
    }

    fn github(&self) -> Self::GitHub {
        ceiba_storage_sql::sqlite::SqliteStorage::github(self)
    }

    fn write_budget(&self) -> Self::WriteBudget {
        ceiba_storage_sql::sqlite::SqliteStorage::write_budget(self)
    }

    fn health(&self) -> Self::Health {
        ceiba_storage_sql::sqlite::SqliteStorage::health(self)
    }

    fn event_inbox(&self) -> Self::Inbox {
        ceiba_storage_sql::sqlite::SqliteStorage::event_inbox(self)
    }

    fn for_writer_questions(&self) -> Self {
        ceiba_storage_sql::sqlite::SqliteStorage::for_writer_questions(self)
    }
}
