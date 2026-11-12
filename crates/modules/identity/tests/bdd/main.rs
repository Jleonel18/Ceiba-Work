//! Acceptance tests (BDD) of the identity module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod steps;
mod support;

use std::collections::HashMap;

use ceiba_identity::application::{
    AccountSummary, ChangePasswordError, CompletePasswordResetError, IssuePasswordResetError,
    ListAccountsError, LogInError, LogOutError, PasswordChanged, RegisterAccountError,
    SessionSummary, ViewTeamCodeError,
};
use ceiba_identity::domain::{SessionId, SessionPolicy};
use ceiba_identity::testing::{
    FakePasswordHasher, FakeSessionTokens, InMemoryAccountRepository,
    InMemoryPasswordResetRepository, InMemorySessionRepository,
};
use cucumber::World;
use support::{FixedClock, QueuedIdGenerator, QueuedTeamCodeGenerator, RecordingEventPublisher};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, Default, World)]
pub struct IdentityWorld {
    pub accounts: InMemoryAccountRepository,
    pub hasher: FakePasswordHasher,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: QueuedIdGenerator,
    pub team_codes: QueuedTeamCodeGenerator,
    /// Result of the last registration attempt.
    pub registration: Option<Result<(), RegisterAccountError>>,
    /// Results of the registrations attempted at the same time.
    pub simultaneous: Vec<Result<(), RegisterAccountError>>,
    /// Result of the last attempt to view the team code, as text.
    pub team_code_view: Option<Result<String, ViewTeamCodeError>>,
    pub sessions: InMemorySessionRepository,
    pub tokens: FakeSessionTokens,
    pub session_policy: SessionPolicy,
    /// The session each device holds: its token and its identifier.
    pub devices: HashMap<String, (String, SessionId)>,
    /// Result of the last login attempt, as the expiry it got.
    pub login: Option<Result<ceiba_kernel::Timestamp, LogInError>>,
    pub logout: Option<Result<(), LogOutError>>,
    pub session_list: Option<Vec<SessionSummary>>,
    /// Result of the last attempt to change a password.
    pub password_change: Option<Result<PasswordChanged, ChangePasswordError>>,
    /// Results of the password changes attempted at the same time.
    pub password_resets: InMemoryPasswordResetRepository,
    /// The last one-time code an admin issued, and when it expires (E1-6).
    pub reset_code: Option<String>,
    pub reset_expiry: Option<ceiba_kernel::Timestamp>,
    pub code_issue: Option<Result<(), IssuePasswordResetError>>,
    pub code_use: Option<Result<(), CompletePasswordResetError>>,
    /// Results of two uses of one code at the same time.
    pub simultaneous_code_uses: Vec<Result<(), CompletePasswordResetError>>,
    /// Result of the last attempt to list the accounts (E1-5).
    pub account_list: Option<Result<Vec<AccountSummary>, ListAccountsError>>,
    pub simultaneous_changes: Vec<Result<PasswordChanged, ChangePasswordError>>,
}

fn main() {
    futures::executor::block_on(
        IdentityWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
