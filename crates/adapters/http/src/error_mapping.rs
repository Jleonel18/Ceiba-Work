//! The translation of every use-case error to [`ApiError`]: one `From` per
//! error enum, so a handler just writes `?`.
//!
//! Logging in is the exception: [`log_in_error`] also needs the clock.
//!
//! Every match is exhaustive, with no catch-all arm: a new variant does not
//! compile until it is given its status and code here. Codes are stable
//! snake_case; the user interface translates them (E13-5).
//!
//! Statuses (D27): 400 malformed body, 401 no session or wrong credentials,
//! 403 not allowed, 404 does not exist, 409 already exists or "changed
//! meanwhile", 413 body too large, 422 data that breaks a rule, 429 and 503
//! limits (D28), 500 internal.

use axum::http::StatusCode;
use ceiba_identity::application::ports::{SecurityError, StorageError};
use ceiba_identity::application::{
    AuthenticateError, ChangePasswordError, CompletePasswordResetError, ExpelMemberError,
    FoundOrganizationError, IssuePasswordResetError, ListMembersError, LogInError, LogOutError,
    ReadmitMemberError, RegenerateTeamCodeError, RegisterWithTeamCodeError, ViewTeamCodeError,
};
use ceiba_identity::domain::{
    EmailViolation, OrganizationNameViolation, PasswordPolicyViolation, UsernameViolation,
};
use ceiba_kernel::Timestamp;

use crate::error::ApiError;
use crate::throttle::retry_after_seconds;

fn unprocessable(code: &'static str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, code)
}

fn conflict(code: &'static str) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, code)
}

fn changed_meanwhile() -> ApiError {
    conflict("changed_meanwhile")
}

fn account_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "account_not_found")
}

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

impl From<SecurityError> for ApiError {
    fn from(error: SecurityError) -> Self {
        Self::internal(format!("security: {}", error.message))
    }
}

impl From<UsernameViolation> for ApiError {
    fn from(violation: UsernameViolation) -> Self {
        unprocessable(match violation {
            UsernameViolation::TooShort => "username_too_short",
            UsernameViolation::TooLong => "username_too_long",
            UsernameViolation::InvalidCharacter => "username_invalid_character",
            UsernameViolation::InvalidStart => "username_invalid_start",
            UsernameViolation::InvalidEnd => "username_invalid_end",
            UsernameViolation::ConsecutiveSeparators => "username_consecutive_separators",
        })
    }
}

impl From<PasswordPolicyViolation> for ApiError {
    fn from(violation: PasswordPolicyViolation) -> Self {
        unprocessable(match violation {
            PasswordPolicyViolation::TooShort => "password_too_short",
            PasswordPolicyViolation::MissingUppercase => "password_missing_uppercase",
            PasswordPolicyViolation::MissingLowercase => "password_missing_lowercase",
            PasswordPolicyViolation::MissingSymbol => "password_missing_symbol",
        })
    }
}

impl From<EmailViolation> for ApiError {
    fn from(violation: EmailViolation) -> Self {
        unprocessable(match violation {
            EmailViolation::Missing => "email_missing",
            EmailViolation::TooLong => "email_too_long",
            EmailViolation::Malformed => "email_malformed",
        })
    }
}

impl From<OrganizationNameViolation> for ApiError {
    fn from(violation: OrganizationNameViolation) -> Self {
        unprocessable(match violation {
            OrganizationNameViolation::Missing => "organization_name_missing",
            OrganizationNameViolation::TooLong => "organization_name_too_long",
        })
    }
}

impl From<FoundOrganizationError> for ApiError {
    fn from(error: FoundOrganizationError) -> Self {
        match error {
            FoundOrganizationError::RegistrationClosed => {
                Self::new(StatusCode::FORBIDDEN, "registration_closed")
            }
            FoundOrganizationError::Username(violation) => violation.into(),
            FoundOrganizationError::UsernameTaken => conflict("username_taken"),
            FoundOrganizationError::Password(violation) => violation.into(),
            FoundOrganizationError::Email(violation) => violation.into(),
            FoundOrganizationError::EmailTaken => conflict("email_taken"),
            FoundOrganizationError::OrganizationName(violation) => violation.into(),
            FoundOrganizationError::Storage(error) => error.into(),
            FoundOrganizationError::Security(error) => error.into(),
        }
    }
}

impl From<RegisterWithTeamCodeError> for ApiError {
    fn from(error: RegisterWithTeamCodeError) -> Self {
        match error {
            RegisterWithTeamCodeError::InvalidTeamCode => unprocessable("invalid_team_code"),
            RegisterWithTeamCodeError::Username(violation) => violation.into(),
            RegisterWithTeamCodeError::UsernameTaken => conflict("username_taken"),
            RegisterWithTeamCodeError::Password(violation) => violation.into(),
            RegisterWithTeamCodeError::Email(violation) => violation.into(),
            RegisterWithTeamCodeError::EmailTaken => conflict("email_taken"),
            RegisterWithTeamCodeError::Storage(error) => error.into(),
            RegisterWithTeamCodeError::Security(error) => error.into(),
        }
    }
}

/// Logging in has no `From`: its wait becomes `Retry-After`, counted from
/// `now` on the server's clock, which a `From` has no access to. Without a
/// `From`, `?` cannot answer it without `Retry-After` by mistake.
pub(crate) fn log_in_error(error: LogInError, now: Timestamp) -> ApiError {
    match error {
        LogInError::InvalidCredentials => {
            ApiError::new(StatusCode::UNAUTHORIZED, "invalid_credentials")
        }
        LogInError::TooManyAttempts { retry_at } => ApiError::too_many_attempts(
            retry_after_seconds(now.as_unix_millis(), retry_at.as_unix_millis()),
        ),
        LogInError::Storage(error) => error.into(),
        LogInError::Security(error) => error.into(),
    }
}

impl From<AuthenticateError> for ApiError {
    fn from(error: AuthenticateError) -> Self {
        match error {
            AuthenticateError::InvalidSession => Self::invalid_session(),
            AuthenticateError::Storage(error) => error.into(),
        }
    }
}

impl From<LogOutError> for ApiError {
    fn from(error: LogOutError) -> Self {
        match error {
            // The same answer for another person's session and one that does
            // not exist, so nobody learns which sessions exist.
            LogOutError::NotYourSession => session_not_found(),
            LogOutError::Storage(error) => error.into(),
        }
    }
}

/// A session that is not the person's, or does not exist, or whose
/// identifier is not even a UUID.
pub(crate) fn session_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "session_not_found")
}

impl From<ChangePasswordError> for ApiError {
    fn from(error: ChangePasswordError) -> Self {
        match error {
            ChangePasswordError::InvalidSession => Self::invalid_session(),
            ChangePasswordError::WrongCurrentPassword => unprocessable("wrong_current_password"),
            ChangePasswordError::SameAsCurrent => unprocessable("same_as_current_password"),
            ChangePasswordError::ChangedMeanwhile => changed_meanwhile(),
            ChangePasswordError::Password(violation) => violation.into(),
            ChangePasswordError::Storage(error) => error.into(),
            ChangePasswordError::Security(error) => error.into(),
        }
    }
}

impl From<ListMembersError> for ApiError {
    fn from(error: ListMembersError) -> Self {
        match error {
            ListMembersError::NotAllowed => Self::not_allowed(),
            ListMembersError::Storage(error) => error.into(),
        }
    }
}

impl From<ViewTeamCodeError> for ApiError {
    fn from(error: ViewTeamCodeError) -> Self {
        match error {
            ViewTeamCodeError::NotAllowed => Self::not_allowed(),
            ViewTeamCodeError::Storage(error) => error.into(),
        }
    }
}

impl From<RegenerateTeamCodeError> for ApiError {
    fn from(error: RegenerateTeamCodeError) -> Self {
        match error {
            RegenerateTeamCodeError::NotAllowed => Self::not_allowed(),
            RegenerateTeamCodeError::Changed => changed_meanwhile(),
            RegenerateTeamCodeError::Storage(error) => error.into(),
            RegenerateTeamCodeError::Security(error) => error.into(),
        }
    }
}

impl From<IssuePasswordResetError> for ApiError {
    fn from(error: IssuePasswordResetError) -> Self {
        match error {
            IssuePasswordResetError::NotAllowed => Self::not_allowed(),
            IssuePasswordResetError::AccountNotFound => account_not_found(),
            IssuePasswordResetError::OwnAccount => unprocessable("own_account"),
            IssuePasswordResetError::TargetIsOwner => unprocessable("target_is_owner"),
            IssuePasswordResetError::BelongsToAnotherOrganization => {
                unprocessable("belongs_to_another_organization")
            }
            IssuePasswordResetError::AccountDeactivated => unprocessable("account_deactivated"),
            IssuePasswordResetError::Changed => changed_meanwhile(),
            IssuePasswordResetError::Storage(error) => error.into(),
            IssuePasswordResetError::Security(error) => error.into(),
        }
    }
}

impl From<CompletePasswordResetError> for ApiError {
    fn from(error: CompletePasswordResetError) -> Self {
        match error {
            CompletePasswordResetError::InvalidCode => unprocessable("invalid_reset_code"),
            CompletePasswordResetError::Password(violation) => violation.into(),
            CompletePasswordResetError::Storage(error) => error.into(),
            CompletePasswordResetError::Security(error) => error.into(),
        }
    }
}

impl From<ExpelMemberError> for ApiError {
    fn from(error: ExpelMemberError) -> Self {
        match error {
            ExpelMemberError::NotAllowed => Self::not_allowed(),
            ExpelMemberError::AccountNotFound => account_not_found(),
            ExpelMemberError::TargetIsOwner => unprocessable("target_is_owner"),
            ExpelMemberError::OwnAccount => unprocessable("own_account"),
            ExpelMemberError::AlreadyExpelled => conflict("already_expelled"),
            ExpelMemberError::Changed => changed_meanwhile(),
            ExpelMemberError::Storage(error) => error.into(),
        }
    }
}

impl From<ReadmitMemberError> for ApiError {
    fn from(error: ReadmitMemberError) -> Self {
        match error {
            ReadmitMemberError::NotAllowed => Self::not_allowed(),
            ReadmitMemberError::AccountNotFound => account_not_found(),
            ReadmitMemberError::OwnAccount => unprocessable("own_account"),
            ReadmitMemberError::NotExpelled => conflict("not_expelled"),
            ReadmitMemberError::Changed => changed_meanwhile(),
            ReadmitMemberError::Storage(error) => error.into(),
        }
    }
}
