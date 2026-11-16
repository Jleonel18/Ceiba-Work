//! The real implementations of the identity ports the HTTP adapter calls
//! the use cases with.

use ceiba_http::IdentityPorts;
use ceiba_identity::application::ports::{EventPublisher, StorageError};
use ceiba_identity::domain::IdentityEvent;
use ceiba_kernel::{SystemClock, UuidV7Generator};
use ceiba_security::{Argon2idPasswordHasher, RandomSessionTokens, RandomTeamCodeGenerator};
use ceiba_storage_sql::postgres::{
    PostgresAccountRepository, PostgresKnownDeviceRepository, PostgresLoginAttemptRepository,
    PostgresOrganizationRepository, PostgresPasswordResetRepository, PostgresSessionRepository,
    PostgresStorage,
};

use crate::hasher::YieldingPasswordHasher;

/// Publishes nothing, on purpose (D27, part 1).
///
/// Every event is already stored in `change_event` by the repository, in
/// the same transaction as the change it describes (D12, D18). The durable
/// delivery of part 2 reads from that log, so it will also deliver the
/// events saved before it existed: nothing published here would be lost by
/// not publishing it now, and publishing in memory after the commit could
/// itself be lost on a crash.
#[derive(Debug, Default, Clone, Copy)]
pub struct StoredEventsOnly;

impl EventPublisher for StoredEventsOnly {
    async fn publish(&self, _event: IdentityEvent) -> Result<(), StorageError> {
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
    hasher: YieldingPasswordHasher<Argon2idPasswordHasher>,
    tokens: RandomSessionTokens,
    team_codes: RandomTeamCodeGenerator,
    events: StoredEventsOnly,
    clock: SystemClock,
    ids: UuidV7Generator<SystemClock>,
}

impl ServerPorts {
    /// Every repository shares the pool of `storage`.
    pub fn new(storage: &PostgresStorage) -> Self {
        Self {
            accounts: storage.accounts(),
            organizations: storage.organizations(),
            sessions: storage.sessions(),
            password_resets: storage.password_resets(),
            login_attempts: storage.login_attempts(),
            known_devices: storage.known_devices(),
            hasher: YieldingPasswordHasher::new(Argon2idPasswordHasher::default()),
            tokens: RandomSessionTokens,
            team_codes: RandomTeamCodeGenerator,
            events: StoredEventsOnly,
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
    type Events = StoredEventsOnly;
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
