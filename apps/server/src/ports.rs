//! The real implementations of the identity and projects ports the HTTP
//! adapter calls the use cases with.

use ceiba_http::{IdentityPorts, ProjectPorts, WorkflowPorts};
use std::sync::Arc;

use ceiba_identity::application::ports::{EventPublisher as IdentityEventPublisher, StorageError};
use ceiba_identity::domain::IdentityEvent;
use ceiba_integration::{IdentityOrganizationAccess, ProjectsWorkflowAccess};
use ceiba_kernel::{Clock, SystemClock, UuidV7Generator};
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
    PostgresSessionRepository, PostgresStorage, PostgresWorkflowRepository,
};
use ceiba_workflow::application::ports::{
    EventPublisher as WorkflowEventPublisher, Retirement, RetirementId, RetirementReservation,
    StatusRetirement, StorageError as WorkflowStorageError,
};
use ceiba_workflow::domain::{ProjectId, StatusId, WorkflowEvent};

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

/// What projects asks of identity, over the same PostgreSQL repositories.
type PostgresOrganizationAccess =
    IdentityOrganizationAccess<PostgresAccountRepository, PostgresOrganizationRepository>;

/// What workflow asks of projects, over the same PostgreSQL repositories.
type PostgresWorkflowAccess =
    ProjectsWorkflowAccess<PostgresProjectRepository, PostgresOrganizationAccess>;

/// What workflow asks of issues before removing a status (D41), while the
/// server does not store issues yet: no status has issues, so every status
/// is reserved, for as long as issues would reserve it.
///
/// **Provisional (E4-1, part 2):** replaced by the bridge
/// `IssuesStatusRetirement` over the PostgreSQL issue repository as soon as
/// that repository exists, in the same part of the story.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoIssuesStored;

impl StatusRetirement for NoIssuesStored {
    async fn reserve(
        &self,
        _project: ProjectId,
        _status: StatusId,
    ) -> Result<Retirement, WorkflowStorageError> {
        let now = SystemClock.now();
        Ok(Retirement::Reserved(RetirementReservation {
            id: RetirementId::new(ceiba_kernel::Id::new_v7(now)),
            until: now.saturating_add(ceiba_issues::domain::RESERVATION_LEASE),
        }))
    }

    async fn release(
        &self,
        _project: ProjectId,
        _status: StatusId,
        _reservation: RetirementId,
    ) -> Result<(), WorkflowStorageError> {
        Ok(())
    }
}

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
    status_retirement: NoIssuesStored,
    hasher: YieldingPasswordHasher<Argon2idPasswordHasher>,
    tokens: RandomSessionTokens,
    team_codes: RandomTeamCodeGenerator,
    project_codes: RandomProjectCodeGenerator,
    events: DeliveryWaker,
    clock: SystemClock,
    ids: UuidV7Generator<SystemClock>,
}

impl ServerPorts {
    /// Every repository shares the pool of `storage`; publishing an event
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
            status_retirement: NoIssuesStored,
            hasher: YieldingPasswordHasher::new(Argon2idPasswordHasher::default()),
            tokens: RandomSessionTokens,
            team_codes: RandomTeamCodeGenerator,
            project_codes: RandomProjectCodeGenerator,
            events: waker,
            clock: SystemClock,
            ids: UuidV7Generator::new(SystemClock),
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
    type StatusRetirement = NoIssuesStored;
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
