//! Pure domain of the identity module: aggregates, value objects, invariants
//! and domain events.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime.

mod account;
mod events;
mod login_attempts;
mod organization;
mod password;
mod password_reset;
mod session;
mod team_code;

pub use account::{Account, AccountId, Email, EmailViolation, Username, UsernameViolation};
pub use events::IdentityEvent;
pub use login_attempts::{AttemptDecision, LoginAttempts, LoginThrottlePolicy};
pub use organization::{
    ExpelViolation, Organization, OrganizationAction, OrganizationId, OrganizationMember,
    OrganizationName, OrganizationNameViolation, OrganizationRole, ReadmitViolation, WrongTeamCode,
};
pub use password::{Password, PasswordHash, PasswordPolicyViolation};
pub use password_reset::{PasswordReset, PasswordResetId};
pub use session::{
    DeviceName, Session, SessionId, SessionPolicy, SessionRenewal, SessionStatus, SessionToken,
    SessionTokenHash,
};
pub use team_code::{InvalidTeamCode, TeamCode};
