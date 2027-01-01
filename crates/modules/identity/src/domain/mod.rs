//! Pure domain of the identity module: aggregates, value objects, invariants
//! and domain events.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime.

mod access_token;
mod account;
mod events;
mod known_device;
mod login_attempts;
mod organization;
mod ownership_transfer;
mod password;
mod password_reset;
mod session;
mod team_code;

pub use access_token::{
    AccessLevel, AccessToken, AccessTokenId, AccessTokenName, AccessTokenStatus,
    InvalidAccessTokenName,
};
pub use account::{
    Account, AccountId, DeactivateViolation, Email, EmailViolation, Username, UsernameViolation,
};
pub use events::IdentityEvent;
pub use known_device::{KnownDevice, KnownDeviceId};
pub use login_attempts::{AttemptCounter, AttemptDecision, LoginAttempts, LoginThrottlePolicy};
pub use organization::{
    Absence, ChangeRoleViolation, ExpelViolation, LeaveViolation, NameChangedMeanwhile,
    Organization, OrganizationAction, OrganizationId, OrganizationMember, OrganizationName,
    OrganizationNameViolation, OrganizationRole, ReadmitViolation, ReturnViolation, WrongTeamCode,
};
pub use ownership_transfer::{
    NoPendingTransfer, OfferViolation, OwnershipTransfer, OwnershipTransferId,
};
pub use password::{Password, PasswordHash, PasswordPolicyViolation};
pub use password_reset::{PasswordReset, PasswordResetId};
pub use session::{
    DeviceName, Session, SessionId, SessionPolicy, SessionRenewal, SessionStatus, SessionToken,
    SessionTokenHash,
};
pub use team_code::{InvalidTeamCode, TeamCode};
