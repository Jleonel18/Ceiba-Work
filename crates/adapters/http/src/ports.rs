use ceiba_identity::application::ports::{
    AccountRepository, EventPublisher, KnownDeviceRepository, LoginAttemptRepository,
    OrganizationRepository, PasswordHasher, PasswordResetRepository, SessionRepository,
    SessionTokens, TeamCodeGenerator,
};
use ceiba_kernel::{Clock, IdGenerator};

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
    type Accounts: AccountRepository + Send + Sync;
    type Organizations: OrganizationRepository + Send + Sync;
    type Sessions: SessionRepository + Send + Sync;
    type PasswordResets: PasswordResetRepository + Send + Sync;
    type LoginAttempts: LoginAttemptRepository + Send + Sync;
    type KnownDevices: KnownDeviceRepository + Send + Sync;
    type Hasher: PasswordHasher + Send + Sync;
    type Tokens: SessionTokens + Send + Sync;
    type TeamCodes: TeamCodeGenerator + Send + Sync;
    type Events: EventPublisher + Send + Sync;
    type Clock: Clock + Send + Sync;
    type Ids: IdGenerator + Send + Sync;

    fn accounts(&self) -> &Self::Accounts;
    fn organizations(&self) -> &Self::Organizations;
    fn sessions(&self) -> &Self::Sessions;
    fn password_resets(&self) -> &Self::PasswordResets;
    fn login_attempts(&self) -> &Self::LoginAttempts;
    fn known_devices(&self) -> &Self::KnownDevices;
    fn hasher(&self) -> &Self::Hasher;
    fn tokens(&self) -> &Self::Tokens;
    fn team_codes(&self) -> &Self::TeamCodes;
    fn events(&self) -> &Self::Events;
    fn clock(&self) -> &Self::Clock;
    fn ids(&self) -> &Self::Ids;
}
