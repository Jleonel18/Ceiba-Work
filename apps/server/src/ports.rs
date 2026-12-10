//! The real implementations of the identity and projects ports the HTTP
//! adapter calls the use cases with.

use ceiba_http::{IdentityPorts, IssuePorts, PlanningPorts, ProjectPorts, WorkflowPorts};
use std::sync::Arc;

use ceiba_identity::application::ports::{EventPublisher as IdentityEventPublisher, StorageError};
use ceiba_identity::domain::IdentityEvent;
use ceiba_integration::{
    IdentityOrganizationAccess, IssuesStatusRetirement, PlanningSprints, ProjectsIssueAccess,
    ProjectsPlanningAccess, ProjectsWorkflowAccess, WorkflowInitialStatus, WorkflowStatuses,
};
use ceiba_issues::application::ports::{
    EventPublisher as IssuesEventPublisher, StorageError as IssuesStorageError,
};
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::{SystemClock, UuidV7Generator};
use ceiba_projects::application::ports::{
    EventPublisher as ProjectsEventPublisher, StorageError as ProjectsStorageError,
};
use ceiba_projects::domain::ProjectEvent;
use ceiba_security::{
    Argon2idPasswordHasher, RandomProjectCodeGenerator, RandomSessionTokens,
    RandomTeamCodeGenerator,
};
use ceiba_storage_sql::postgres::{
    PostgresAccountRepository, PostgresKnownDeviceRepository, PostgresLoginAttemptRepository,
    PostgresOrganizationRepository, PostgresPasswordResetRepository, PostgresProjectRepository,
    PostgresSessionRepository, PostgresStorage, PostgresWorkflowRepository, PostgresWriteBudget,
};
use ceiba_storage_sql::postgres::{PostgresIssueRepository, PostgresSprintRepository};
use ceiba_workflow::application::ports::{
    EventPublisher as WorkflowEventPublisher, StorageError as WorkflowStorageError,
};
use ceiba_workflow::domain::WorkflowEvent;

use tokio::sync::Notify;

use crate::hasher::YieldingPasswordHasher;

/// Wakes the delivery of events to their subscribers (D29).
///
/// The log guarantees delivery: every event is stored in `change_event` in
/// the same transaction as its change (D12, D18), and the delivery reads it
/// from there, so nothing is lost if this wake-up never happens. Publishing
/// only shortens the wait for the next pass, which would come within
/// [`DELIVERY_INTERVAL`](crate::DELIVERY_INTERVAL) anyway. It is the
/// `EventPublisher` of identity and of projects.
///
/// Clones share one wake-up: a call to `publish` while delivery is busy is
/// remembered, so the next wait ends at once.
#[derive(Debug, Default, Clone)]
pub struct DeliveryWaker {
    notify: Arc<Notify>,
}

impl DeliveryWaker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Completes when something was published since the last time it
    /// completed.
    pub async fn notified(&self) {
        self.notify.notified().await;
    }
}

impl IdentityEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: IdentityEvent) -> Result<(), StorageError> {
        self.notify.notify_one();
        Ok(())
    }
}

impl ProjectsEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: ProjectEvent) -> Result<(), ProjectsStorageError> {
        self.notify.notify_one();
        Ok(())
    }
}

impl WorkflowEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: WorkflowEvent) -> Result<(), WorkflowStorageError> {
        self.notify.notify_one();
        Ok(())
    }
}

impl ceiba_planning::application::ports::EventPublisher for DeliveryWaker {
    async fn publish(
        &self,
        _event: ceiba_planning::domain::SprintEvent,
    ) -> Result<(), ceiba_planning::application::ports::StorageError> {
        self.notify.notify_one();
        Ok(())
    }
}

impl IssuesEventPublisher for DeliveryWaker {
    async fn publish(&self, _event: IssueEvent) -> Result<(), IssuesStorageError> {
        self.notify.notify_one();
        Ok(())
    }
}

/// What projects asks of identity, over the same PostgreSQL repositories.
type PostgresOrganizationAccess =
    IdentityOrganizationAccess<PostgresAccountRepository, PostgresOrganizationRepository>;

/// What workflow asks of projects, over the same PostgreSQL repositories.
type PostgresWorkflowAccess =
    ProjectsWorkflowAccess<PostgresProjectRepository, PostgresOrganizationAccess>;

/// What workflow asks of issues while removing a status (D42), over the
/// same PostgreSQL issue repository.
type PostgresStatusRetirement = IssuesStatusRetirement<PostgresIssueRepository>;

/// What issues asks of projects and of workflow (D40, D43), over the same
/// PostgreSQL repositories.
type PostgresIssueAccess =
    ProjectsIssueAccess<PostgresProjectRepository, PostgresOrganizationAccess>;
/// What planning asks of projects, over the same PostgreSQL repositories.
type PostgresPlanningAccess =
    ProjectsPlanningAccess<PostgresProjectRepository, PostgresOrganizationAccess>;
type PostgresInitialStatus = WorkflowInitialStatus<PostgresWorkflowRepository>;
type PostgresWorkflowStatus = WorkflowStatuses<PostgresWorkflowRepository>;
/// What issues asks of planning about a sprint (D55).
type PostgresIssueSprints = PlanningSprints<PostgresSprintRepository>;

/// The server's ports: PostgreSQL, Argon2id kept off the async workers, the
/// random source of the system and its clock.
#[derive(Debug)]
pub struct ServerPorts {
    accounts: PostgresAccountRepository,
    organizations: PostgresOrganizationRepository,
    sessions: PostgresSessionRepository,
    password_resets: PostgresPasswordResetRepository,
    login_attempts: PostgresLoginAttemptRepository,
    known_devices: PostgresKnownDeviceRepository,
    projects: PostgresProjectRepository,
    access: PostgresOrganizationAccess,
    workflows: PostgresWorkflowRepository,
    workflow_access: PostgresWorkflowAccess,
    status_retirement: PostgresStatusRetirement,
    issues: PostgresIssueRepository,
    issue_access: PostgresIssueAccess,
    sprints: PostgresSprintRepository,
    planning_access: PostgresPlanningAccess,
    initial_status: PostgresInitialStatus,
    workflow_status: PostgresWorkflowStatus,
    issue_sprints: PostgresIssueSprints,
    hasher: YieldingPasswordHasher<Argon2idPasswordHasher>,
    tokens: RandomSessionTokens,
    team_codes: RandomTeamCodeGenerator,
    project_codes: RandomProjectCodeGenerator,
    events: DeliveryWaker,
    clock: SystemClock,
    ids: UuidV7Generator<SystemClock>,
    write_budget: PostgresWriteBudget,
}

impl ServerPorts {
    /// Every repository shares the pool of `storage`, except the questions
    /// about who may write issues ([`PostgresStorage::for_writer_questions`]);
    /// publishing an event
    /// wakes `waker`.
    pub fn new(storage: &PostgresStorage, waker: DeliveryWaker) -> Self {
        Self {
            accounts: storage.accounts(),
            organizations: storage.organizations(),
            sessions: storage.sessions(),
            password_resets: storage.password_resets(),
            login_attempts: storage.login_attempts(),
            known_devices: storage.known_devices(),
            projects: storage.projects(),
            access: IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            workflows: storage.workflows(),
            workflow_access: ProjectsWorkflowAccess::new(
                storage.projects(),
                IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            ),
            status_retirement: IssuesStatusRetirement::new(storage.issues()),
            issues: storage.issues(),
            // Through the pool kept for the questions about the writers:
            // creating and editing ask again while holding the copy of the
            // writers of the project, and the saves waiting for it may hold
            // every connection of the main pool (D46).
            issue_access: {
                let asking = storage.for_writer_questions();
                ProjectsIssueAccess::new(
                    asking.projects(),
                    IdentityOrganizationAccess::new(asking.accounts(), asking.organizations()),
                )
            },
            initial_status: WorkflowInitialStatus::new(storage.workflows()),
            workflow_status: WorkflowStatuses::new(storage.workflows()),
            sprints: storage.sprints(),
            issue_sprints: PlanningSprints::new(storage.sprints()),
            planning_access: ProjectsPlanningAccess::new(
                storage.projects(),
                IdentityOrganizationAccess::new(storage.accounts(), storage.organizations()),
            ),
            hasher: YieldingPasswordHasher::new(Argon2idPasswordHasher::default()),
            tokens: RandomSessionTokens,
            team_codes: RandomTeamCodeGenerator,
            project_codes: RandomProjectCodeGenerator,
            events: waker,
            clock: SystemClock,
            ids: UuidV7Generator::new(SystemClock),
            write_budget: storage.write_budget(),
        }
    }
}

impl IdentityPorts for ServerPorts {
    type Accounts = PostgresAccountRepository;
    type Organizations = PostgresOrganizationRepository;
    type Sessions = PostgresSessionRepository;
    type PasswordResets = PostgresPasswordResetRepository;
    type LoginAttempts = PostgresLoginAttemptRepository;
    type KnownDevices = PostgresKnownDeviceRepository;
    type Hasher = YieldingPasswordHasher<Argon2idPasswordHasher>;
    type Tokens = RandomSessionTokens;
    type TeamCodes = RandomTeamCodeGenerator;
    type Events = DeliveryWaker;
    type Clock = SystemClock;
    type Ids = UuidV7Generator<SystemClock>;
    type WriteBudget = PostgresWriteBudget;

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

impl ProjectPorts for ServerPorts {
    type Projects = PostgresProjectRepository;
    type Access = PostgresOrganizationAccess;
    // The same waker as identity's: any stored event shortens the wait of
    // the delivery (D29).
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

impl WorkflowPorts for ServerPorts {
    type Workflows = PostgresWorkflowRepository;
    type WorkflowAccess = PostgresWorkflowAccess;
    type StatusRetirement = PostgresStatusRetirement;
    // The same waker: any stored event shortens the wait of the delivery.
    type WorkflowEvents = DeliveryWaker;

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
}

impl IssuePorts for ServerPorts {
    type Issues = PostgresIssueRepository;
    type IssueAccess = PostgresIssueAccess;
    type InitialStatus = PostgresInitialStatus;
    type WorkflowStatus = PostgresWorkflowStatus;
    type IssueSprints = PostgresIssueSprints;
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
    fn issue_events(&self) -> &Self::IssueEvents {
        &self.events
    }
}

impl PlanningPorts for ServerPorts {
    type Sprints = PostgresSprintRepository;
    type PlanningAccess = PostgresPlanningAccess;
    type PlanningEvents = DeliveryWaker;

    fn sprints(&self) -> &Self::Sprints {
        &self.sprints
    }
    fn planning_access(&self) -> &Self::PlanningAccess {
        &self.planning_access
    }
    fn planning_events(&self) -> &Self::PlanningEvents {
        &self.events
    }
}
