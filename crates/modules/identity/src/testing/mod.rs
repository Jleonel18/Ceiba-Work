//! Test support, behind the `testing` feature: in-memory adapters of the
//! ports, a fake password hasher and the contract every adapter of a port
//! must honour.
//!
//! It lives in the library, not under `tests/`, so the crates that implement
//! the ports (SQL storage, security) can run the same contract against their
//! adapters.

// Test code: a poisoned lock or a failed step must stop the test at once.
#![allow(clippy::unwrap_used, clippy::expect_used)]

pub mod access_token_repository_contract;
pub mod account_repository_contract;
pub mod event_inbox_contract;
mod fake_password_hasher;
mod fake_session_tokens;
mod in_memory;
mod in_memory_access_tokens;
mod in_memory_event_inbox;
mod in_memory_known_devices;
mod in_memory_login_attempts;
mod in_memory_organizations;
mod in_memory_password_resets;
mod in_memory_sessions;
pub mod known_device_repository_contract;
pub mod login_attempt_repository_contract;
pub mod organization_repository_contract;
pub mod password_hasher_contract;
pub mod password_reset_repository_contract;
mod seed;
pub mod session_repository_contract;

pub use fake_password_hasher::FakePasswordHasher;
pub use fake_session_tokens::FakeSessionTokens;
pub use in_memory::InMemoryAccountRepository;
pub use in_memory_access_tokens::InMemoryAccessTokenRepository;
pub use in_memory_event_inbox::InMemoryIdentityEventInbox;
pub use in_memory_known_devices::InMemoryKnownDeviceRepository;
pub use in_memory_login_attempts::InMemoryLoginAttemptRepository;
pub use in_memory_organizations::InMemoryOrganizationRepository;
pub use in_memory_password_resets::InMemoryPasswordResetRepository;
pub use in_memory_sessions::InMemorySessionRepository;
