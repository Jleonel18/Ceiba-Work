//! Acceptance tests (BDD) of the identity module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod access_tokens;
mod activation;
mod founding;
mod joining;
mod leaving;
mod ownership;
mod renaming;
mod steps;
mod support;

use std::collections::HashMap;

use ceiba_identity::application::{
    ChangePasswordError, CompletePasswordResetError, FoundOrganizationError,
    IssuePasswordResetError, ListMembersError, LogInError, LogOutError, MemberSummary,
    OpenLocalWorkspaceError, OrganizationSummary, PasswordChanged, RegenerateTeamCodeError,
    RegisterWithTeamCodeError, SessionSummary, ViewTeamCodeError,
};
use ceiba_identity::domain::{
    EmailViolation, LoginThrottlePolicy, OrganizationId, OrganizationNameViolation,
    PasswordPolicyViolation, SessionId, SessionPolicy, UsernameViolation,
};
use ceiba_identity::testing::{
    FakeSessionTokens, InMemoryAccessTokenRepository, InMemoryAccountRepository,
    InMemoryKnownDeviceRepository, InMemoryLoginAttemptRepository, InMemorySessionRepository,
};
use cucumber::World;
use support::{
    CountingPasswordHasher, FixedClock, QueuedIdGenerator, QueuedTeamCodeGenerator,
    RecordingEventPublisher,
};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, Default, World)]
pub struct IdentityWorld {
    pub accounts: InMemoryAccountRepository,
    pub hasher: CountingPasswordHasher,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: QueuedIdGenerator,
    pub team_codes: QueuedTeamCodeGenerator,
    /// The organization the scenario is about: the one its first account
    /// founded.
    pub organization: Option<OrganizationId>,
    /// Result of the last attempt to found an organization or to register
    /// with a team code.
    pub registration: Option<Result<(), Rejection>>,
    /// Results of the attempts made at the same time.
    pub simultaneous: Vec<Result<(), Rejection>>,
    /// Result of the last attempt to view the team code, as text.
    pub team_code_view: Option<Result<String, ViewTeamCodeError>>,
    pub sessions: InMemorySessionRepository,
    pub tokens: FakeSessionTokens,
    pub session_policy: SessionPolicy,
    pub access_tokens: InMemoryAccessTokenRepository,
    /// The personal tokens by their names: the text and the identifier.
    pub handed_tokens: HashMap<String, (String, ceiba_identity::domain::AccessTokenId)>,
    pub token_creation: Option<Result<(), ceiba_identity::application::CreateAccessTokenError>>,
    pub token_revocation: Option<Result<(), ceiba_identity::application::RevokeAccessTokenError>>,
    /// The session each device holds: its token and its identifier.
    pub devices: HashMap<String, (String, SessionId)>,
    /// Result of the last login attempt, as the expiry it got.
    pub login: Option<Result<ceiba_kernel::Timestamp, LogInError>>,
    pub logout: Option<Result<(), LogOutError>>,
    pub session_list: Option<Vec<SessionSummary>>,
    /// Result of the last attempt to change a password.
    pub password_change: Option<Result<PasswordChanged, ChangePasswordError>>,
    /// The last one-time code issued, and when it expires (E1-6).
    pub reset_code: Option<String>,
    pub reset_expiry: Option<ceiba_kernel::Timestamp>,
    pub code_issue: Option<Result<(), IssuePasswordResetError>>,
    pub code_use: Option<Result<(), CompletePasswordResetError>>,
    /// Results of two uses of one code at the same time.
    pub simultaneous_code_uses: Vec<Result<(), CompletePasswordResetError>>,
    /// Result of the last attempt to list the members (E1-5).
    pub member_list: Option<Result<Vec<MemberSummary>, ListMembersError>>,
    /// Result of the last attempt to expel or to readmit a member (E1-7).
    pub expulsion: Option<Result<(), ceiba_identity::application::ExpelMemberError>>,
    pub readmission: Option<Result<(), ceiba_identity::application::ReadmitMemberError>>,
    /// Result of the last attempt to change a role (E18-4).
    pub role_change: Option<Result<(), ceiba_identity::application::ChangeOrganizationRoleError>>,
    /// Results of two changes of role attempted at the same time.
    pub simultaneous_role_changes:
        Vec<Result<(), ceiba_identity::application::ChangeOrganizationRoleError>>,
    /// Result of the last attempt to take a step of a transfer of ownership
    /// (E18-5).
    pub transfer: Option<Result<(), ownership::Refusal>>,
    /// Results of two of those steps attempted at the same time.
    pub simultaneous_transfers: Vec<Result<(), ownership::Refusal>>,
    /// The transfer a window that was not refreshed still shows.
    pub seen_transfer: Option<ceiba_identity::domain::OwnershipTransferId>,
    /// Result of the last attempt to deactivate or to reactivate an account
    /// (E1-10).
    pub deactivation: Option<Result<(), ceiba_identity::application::DeactivateAccountError>>,
    pub reactivation: Option<Result<(), ceiba_identity::application::ReactivateAccountError>>,
    /// The organization created besides the one of the scenario,
    /// and the result of the last attempt to join one (E18-2).
    pub other_organization: Option<OrganizationId>,
    pub joining: Option<Result<(), ceiba_identity::application::JoinOrganizationError>>,
    pub simultaneous_joins: Vec<Result<(), ceiba_identity::application::JoinOrganizationError>>,
    /// How many organizations a person may own, when the scenario says it,
    /// and the result of the last attempt to found one more (E18-1).
    pub max_owned: Option<u32>,
    pub founding: Option<Result<(), ceiba_identity::application::FoundAnotherOrganizationError>>,
    pub simultaneous_foundings:
        Vec<Result<(), ceiba_identity::application::FoundAnotherOrganizationError>>,
    /// Result of the last attempt to rename the organization, as its name,
    /// and of two attempts at the same time (E18-8).
    pub renaming: Option<Result<String, ceiba_identity::application::RenameOrganizationError>>,
    pub simultaneous_renamings:
        Vec<Result<String, ceiba_identity::application::RenameOrganizationError>>,
    /// Result of the last attempt to leave the organization, and of two
    /// attempts at the same time (E18-9).
    pub leaving: Option<Result<(), ceiba_identity::application::LeaveOrganizationError>>,
    pub simultaneous_leavings: Vec<Result<(), ceiba_identity::application::LeaveOrganizationError>>,
    /// Whether each of two things done at the same time was saved.
    pub saved_at_once: Vec<bool>,
    /// Results of two expulsions attempted at the same time.
    pub simultaneous_expulsions: Vec<Result<(), ceiba_identity::application::ExpelMemberError>>,
    /// Results of the password changes attempted at the same time.
    pub simultaneous_changes: Vec<Result<PasswordChanged, ChangePasswordError>>,
    /// Result of the last attempt to regenerate the team code (E1-8), as
    /// the new code in text.
    pub team_code_regeneration: Option<Result<String, RegenerateTeamCodeError>>,
    /// Results of the regenerations attempted at the same time.
    pub simultaneous_regenerations: Vec<Result<String, RegenerateTeamCodeError>>,
    /// The consecutive login attempts of each username (E1-11).
    pub login_attempts: InMemoryLoginAttemptRepository,
    pub throttle_policy: LoginThrottlePolicy,
    /// The known devices of each account (E1-11).
    pub known_devices: InMemoryKnownDeviceRepository,
    /// The mark of known device each named device keeps, as a browser keeps
    /// its cookie: the last one a login handed out to it.
    pub device_marks: HashMap<String, String>,
    /// Results of the login attempts made one after another, or at the same
    /// time, by the last step that made several.
    pub attempt_results: Vec<Result<ceiba_kernel::Timestamp, LogInError>>,
    /// The instant of the last login attempt, to measure its wait.
    pub login_at: Option<ceiba_kernel::Timestamp>,
    /// Passwords hashed or verified during the last step that logged in.
    pub password_checks: Option<usize>,
    /// Result of the last query of one's own organizations (E13-3).
    pub my_organizations: Option<Vec<OrganizationSummary>>,
    /// Result of the last query of one's own account (E13-3).
    pub my_account: Option<Option<ceiba_identity::application::MyAccount>>,
    /// Result of the last question about the server (D36).
    pub server_status: Option<ceiba_identity::application::ServerStatus>,
}

/// Why founding an organization (E1-1) or registering with a team code
/// (E1-2) was rejected: the reasons of both use cases in one type, so the
/// steps about a rejected registration serve both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    Closed,
    InvalidTeamCode,
    Username(UsernameViolation),
    UsernameTaken,
    Password(PasswordPolicyViolation),
    Email(EmailViolation),
    EmailTaken,
    OrganizationName(OrganizationNameViolation),
    /// The local workspace already has its account (E13-1).
    AlreadyOpen,
    /// A storage or security failure, which no scenario expects.
    Failure(String),
}

impl From<FoundOrganizationError> for Rejection {
    fn from(error: FoundOrganizationError) -> Self {
        match error {
            FoundOrganizationError::RegistrationClosed => Self::Closed,
            FoundOrganizationError::Username(violation) => Self::Username(violation),
            FoundOrganizationError::UsernameTaken => Self::UsernameTaken,
            FoundOrganizationError::Password(violation) => Self::Password(violation),
            FoundOrganizationError::Email(violation) => Self::Email(violation),
            FoundOrganizationError::EmailTaken => Self::EmailTaken,
            FoundOrganizationError::OrganizationName(violation) => {
                Self::OrganizationName(violation)
            }
            other => Self::Failure(format!("{other:?}")),
        }
    }
}

impl From<OpenLocalWorkspaceError> for Rejection {
    fn from(error: OpenLocalWorkspaceError) -> Self {
        match error {
            OpenLocalWorkspaceError::AlreadyOpen => Self::AlreadyOpen,
            OpenLocalWorkspaceError::Username(violation) => Self::Username(violation),
            OpenLocalWorkspaceError::OrganizationName(violation) => {
                Self::OrganizationName(violation)
            }
            other => Self::Failure(format!("{other:?}")),
        }
    }
}

impl From<RegisterWithTeamCodeError> for Rejection {
    fn from(error: RegisterWithTeamCodeError) -> Self {
        match error {
            RegisterWithTeamCodeError::InvalidTeamCode => Self::InvalidTeamCode,
            RegisterWithTeamCodeError::Username(violation) => Self::Username(violation),
            RegisterWithTeamCodeError::UsernameTaken => Self::UsernameTaken,
            RegisterWithTeamCodeError::Password(violation) => Self::Password(violation),
            RegisterWithTeamCodeError::Email(violation) => Self::Email(violation),
            RegisterWithTeamCodeError::EmailTaken => Self::EmailTaken,
            other => Self::Failure(format!("{other:?}")),
        }
    }
}

fn main() {
    futures::executor::block_on(
        IdentityWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
