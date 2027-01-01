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
use ceiba_ai::application::ports::{ProviderError, StorageError as AiStorageError};
use ceiba_ai::application::{
    AskError, ConnectError as ConnectAiError, DisconnectError as DisconnectAiError,
    ViewError as ViewAiError,
};
use ceiba_ai::domain::ConversationViolation;
use ceiba_email::application::PreferenceError;
use ceiba_github::application::ports::{GitHubError, StorageError as GitHubStorageError};
use ceiba_github::application::{
    ConnectError, DisconnectError, IssueGitHubError, ListError as ListRepositoriesError, SyncError,
};
use ceiba_identity::application::ports::{SecurityError, StorageError};
use ceiba_identity::application::{
    AuthenticateAccessTokenError, AuthenticateError, ChangeOrganizationRoleError,
    ChangePasswordError, CompletePasswordResetError, CreateAccessTokenError,
    DeactivateAccountError, ExpelMemberError, FoundAnotherOrganizationError,
    FoundOrganizationError, IssuePasswordResetError, JoinOrganizationError, LeaveOrganizationError,
    ListMembersError, LogInError, LogOutError, OfferOwnershipError, OpenLocalWorkspaceError,
    OwnershipTransferError, ReadmitMemberError, RegenerateTeamCodeError, RegisterWithTeamCodeError,
    RenameOrganizationError, RevokeAccessTokenError, ViewOwnershipTransferError, ViewTeamCodeError,
};
use ceiba_identity::domain::{
    EmailViolation, InvalidAccessTokenName, OrganizationNameViolation, PasswordPolicyViolation,
    UsernameViolation,
};
use ceiba_insights::application::{ListProjectActivityError, ViewReportsError};
use ceiba_issues::application::ports::StorageError as IssueStorageError;
use ceiba_issues::application::{
    AddCommentError, AttachmentError, BulkError, BulkFailure, CreateIssueError, DeleteIssueError,
    EditIssueError, ListIssueCommentsError, ListIssueHistoryError, ListIssueWatchersError,
    ListIssuesError, RankIssueError, TransitionIssueError, UnwatchIssueError, WatchIssueError,
};
use ceiba_issues::domain::{
    AttachmentViolation, CommentViolation, DateViolation, IssueViolation, LabelViolation,
    TitleViolation,
};
use ceiba_kernel::Timestamp;
use ceiba_mcp::application::ServeError;
use ceiba_notifications::application::BellError;
use ceiba_planning::application::ports::StorageError as PlanningStorageError;
use ceiba_planning::application::{
    CloseSprintError, CreateSprintError, EditSprintError, ListSprintsError, StartSprintError,
    VersionError,
};
use ceiba_planning::domain::{SprintViolation, VersionViolation};
use ceiba_plugins::application::ports::{DownloadError, StorageError as PluginsStorageError};
use ceiba_plugins::application::{
    ChoosePluginsError, DownloadPluginError, ErasePluginDataError, TurnProjectPluginError,
    ViewPluginsError, ViewProjectPluginsError,
};
use ceiba_plugins::domain::SelectionViolation;
use ceiba_projects::application::ports::{
    CodeGenerationError, StorageError as ProjectsStorageError,
};
use ceiba_projects::application::{
    AddProjectMemberError, BecomeProjectAdminError, ChangeProjectMemberRoleError,
    ChangeProjectRulesError, CreateProjectError, DeleteProjectError, EditProjectError,
    JoinProjectWithCodeError, ListMyProjectsError, ListOrganizationProjectsError,
    ListProjectMembersError, OpenProjectError, RegenerateProjectCodeError,
    RemoveProjectMemberError, ViewProjectCodeError,
};
use ceiba_projects::domain::{
    ProjectDescriptionViolation, ProjectKeyViolation, ProjectNameViolation,
};
use ceiba_search::application::{ExportIssuesError, FilterError, ImportError, SearchIssuesError};
use ceiba_search::domain::{
    FileError, FilterViolation, QueryError, QueryProblem, RowProblem, UnknownValue,
};
use ceiba_workflow::application::ports::StorageError as WorkflowStorageError;
use ceiba_workflow::application::{ConfigureWorkflowError, ViewWorkflowError};
use ceiba_workflow::domain::{StatusNameViolation, WorkflowViolation};

use crate::error::ApiError;
use crate::throttle::retry_after_seconds;

fn unprocessable(code: &'static str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, code)
}

fn conflict(code: &'static str) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, code)
}

pub(crate) fn changed_meanwhile() -> ApiError {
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

impl From<ProjectsStorageError> for ApiError {
    fn from(error: ProjectsStorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

impl From<CodeGenerationError> for ApiError {
    fn from(error: CodeGenerationError) -> Self {
        Self::internal(format!("security: {}", error.message))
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
            OrganizationNameViolation::InvalidCharacter => "organization_name_invalid_character",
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

impl From<OpenLocalWorkspaceError> for ApiError {
    fn from(error: OpenLocalWorkspaceError) -> Self {
        match error {
            // Opened once, like founding a second organization (D63).
            OpenLocalWorkspaceError::AlreadyOpen => {
                Self::new(StatusCode::FORBIDDEN, "registration_closed")
            }
            OpenLocalWorkspaceError::Username(violation) => violation.into(),
            OpenLocalWorkspaceError::OrganizationName(violation) => violation.into(),
            OpenLocalWorkspaceError::Storage(error) => error.into(),
            OpenLocalWorkspaceError::Security(error) => error.into(),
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

impl From<FoundAnotherOrganizationError> for ApiError {
    fn from(error: FoundAnotherOrganizationError) -> Self {
        match error {
            FoundAnotherOrganizationError::NotAllowed => Self::not_allowed(),
            FoundAnotherOrganizationError::OrganizationName(violation) => violation.into(),
            FoundAnotherOrganizationError::TooMany => conflict("organization_limit_reached"),
            FoundAnotherOrganizationError::Changed => changed_meanwhile(),
            FoundAnotherOrganizationError::Storage(error) => error.into(),
            FoundAnotherOrganizationError::Security(error) => error.into(),
        }
    }
}

impl From<RenameOrganizationError> for ApiError {
    fn from(error: RenameOrganizationError) -> Self {
        match error {
            RenameOrganizationError::NotAllowed => Self::not_allowed(),
            RenameOrganizationError::OrganizationName(violation) => violation.into(),
            RenameOrganizationError::Changed => changed_meanwhile(),
            RenameOrganizationError::Storage(error) => error.into(),
        }
    }
}

impl From<JoinOrganizationError> for ApiError {
    fn from(error: JoinOrganizationError) -> Self {
        match error {
            JoinOrganizationError::NotAllowed => Self::not_allowed(),
            JoinOrganizationError::InvalidTeamCode => unprocessable("invalid_team_code"),
            JoinOrganizationError::AlreadyMember => conflict("already_organization_member"),
            JoinOrganizationError::Expelled => {
                Self::new(StatusCode::FORBIDDEN, "expelled_from_organization")
            }
            JoinOrganizationError::Changed => changed_meanwhile(),
            JoinOrganizationError::Storage(error) => error.into(),
        }
    }
}

/// Logging in has no `From`: its wait becomes `Retry-After`, counted from
/// `now` on the server's clock, which a `From` has no access to. Without a
/// `From`, `?` cannot answer it without `Retry-After` by mistake.
pub(crate) fn log_in_error(error: LogInError, now: Timestamp) -> ApiError {
    match error {
        LogInError::InvalidCredentials { .. } => {
            ApiError::new(StatusCode::UNAUTHORIZED, "invalid_credentials")
        }
        LogInError::TooManyAttempts { retry_at } => ApiError::too_many_attempts(
            retry_after_seconds(now.as_unix_millis(), retry_at.as_unix_millis()),
        ),
        // Only whoever gave the right password gets here (E1-10).
        LogInError::AccountDeactivated => {
            ApiError::new(StatusCode::FORBIDDEN, "account_deactivated")
        }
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

/// Without a `From`, as [`log_in_error`]: its wait is counted from `now`.
pub(crate) fn change_password_error(error: ChangePasswordError, now: Timestamp) -> ApiError {
    match error {
        ChangePasswordError::InvalidSession => ApiError::invalid_session(),
        ChangePasswordError::WrongCurrentPassword => unprocessable("wrong_current_password"),
        ChangePasswordError::TooManyAttempts { retry_at } => ApiError::too_many_attempts(
            retry_after_seconds(now.as_unix_millis(), retry_at.as_unix_millis()),
        ),
        ChangePasswordError::SameAsCurrent => unprocessable("same_as_current_password"),
        ChangePasswordError::ChangedMeanwhile => changed_meanwhile(),
        ChangePasswordError::Password(violation) => violation.into(),
        ChangePasswordError::Storage(error) => error.into(),
        ChangePasswordError::Security(error) => error.into(),
    }
}

/// Without a `From`, as [`log_in_error`]: its wait is counted from `now`.
pub(crate) fn deactivate_account_error(error: DeactivateAccountError, now: Timestamp) -> ApiError {
    match error {
        DeactivateAccountError::InvalidSession => ApiError::invalid_session(),
        // Of which organizations, `GET /me` says.
        DeactivateAccountError::IsOwner(_) => conflict("owner_must_transfer"),
        DeactivateAccountError::WrongPassword => unprocessable("wrong_current_password"),
        DeactivateAccountError::TooManyAttempts { retry_at } => ApiError::too_many_attempts(
            retry_after_seconds(now.as_unix_millis(), retry_at.as_unix_millis()),
        ),
        DeactivateAccountError::Changed => changed_meanwhile(),
        DeactivateAccountError::Storage(error) => error.into(),
        DeactivateAccountError::Security(error) => error.into(),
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

impl From<LeaveOrganizationError> for ApiError {
    fn from(error: LeaveOrganizationError) -> Self {
        match error {
            LeaveOrganizationError::NotAllowed => Self::not_allowed(),
            LeaveOrganizationError::IsOwner => conflict("owner_must_transfer"),
            LeaveOrganizationError::Changed => changed_meanwhile(),
            LeaveOrganizationError::Storage(error) => error.into(),
        }
    }
}

impl From<ChangeOrganizationRoleError> for ApiError {
    fn from(error: ChangeOrganizationRoleError) -> Self {
        match error {
            ChangeOrganizationRoleError::NotAllowed => Self::not_allowed(),
            ChangeOrganizationRoleError::AccountNotFound => account_not_found(),
            ChangeOrganizationRoleError::TargetIsOwner => unprocessable("target_is_owner"),
            ChangeOrganizationRoleError::OwnerByTransfer => unprocessable("owner_by_transfer"),
            ChangeOrganizationRoleError::MemberExpelled => conflict("member_expelled"),
            ChangeOrganizationRoleError::SameRole => conflict("same_organization_role"),
            ChangeOrganizationRoleError::AccountDeactivated => unprocessable("account_deactivated"),
            ChangeOrganizationRoleError::OwnerDeactivated => conflict("owner_deactivated"),
            ChangeOrganizationRoleError::Changed => changed_meanwhile(),
            ChangeOrganizationRoleError::Storage(error) => error.into(),
        }
    }
}

impl From<ViewOwnershipTransferError> for ApiError {
    fn from(error: ViewOwnershipTransferError) -> Self {
        match error {
            ViewOwnershipTransferError::NotAllowed => Self::not_allowed(),
            ViewOwnershipTransferError::Storage(error) => error.into(),
        }
    }
}

impl From<OfferOwnershipError> for ApiError {
    fn from(error: OfferOwnershipError) -> Self {
        match error {
            OfferOwnershipError::NotAllowed => Self::not_allowed(),
            OfferOwnershipError::AccountNotFound => account_not_found(),
            OfferOwnershipError::AlreadyOwner => unprocessable("target_is_owner"),
            OfferOwnershipError::MemberExpelled => conflict("member_expelled"),
            OfferOwnershipError::AccountDeactivated => unprocessable("account_deactivated"),
            OfferOwnershipError::AlreadyPending => conflict("ownership_transfer_pending"),
            OfferOwnershipError::Changed => changed_meanwhile(),
            OfferOwnershipError::Storage(error) => error.into(),
        }
    }
}

/// Cancelling, accepting or rejecting. Without a pending transfer for the
/// actor there is nothing to act on: whoever is not part of one is not told
/// that it exists (D102).
impl From<OwnershipTransferError> for ApiError {
    fn from(error: OwnershipTransferError) -> Self {
        match error {
            OwnershipTransferError::NotAllowed => Self::not_allowed(),
            OwnershipTransferError::NoTransfer => {
                Self::new(StatusCode::NOT_FOUND, "ownership_transfer_not_found")
            }
            OwnershipTransferError::Changed => changed_meanwhile(),
            OwnershipTransferError::Storage(error) => error.into(),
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

/// The project does not exist, belongs to another organization, or the
/// person is not a member of it (D24): one answer for all, so nobody learns
/// which projects exist. Also the answer to an identifier that is not even
/// a UUID.
pub(crate) fn project_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "project_not_found")
}

/// The account is not a member of the project, or its access no longer
/// counts (D25), or its identifier is not even a UUID.
pub(crate) fn project_member_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "project_member_not_found")
}

/// A template the server does not have (D83).
pub(crate) fn template_not_available() -> ApiError {
    unprocessable("template_not_available")
}

/// A language the product does not speak: only `es` and `en` (D35, D37).
pub(crate) fn unknown_language() -> ApiError {
    unprocessable("unknown_language")
}

pub(crate) fn unknown_organization_role() -> ApiError {
    unprocessable("unknown_organization_role")
}

pub(crate) fn unknown_project_role() -> ApiError {
    unprocessable("unknown_project_role")
}

impl From<ProjectNameViolation> for ApiError {
    fn from(violation: ProjectNameViolation) -> Self {
        unprocessable(match violation {
            ProjectNameViolation::Missing => "project_name_missing",
            ProjectNameViolation::TooLong => "project_name_too_long",
            ProjectNameViolation::InvalidCharacter => "project_name_invalid_character",
        })
    }
}

impl From<ProjectKeyViolation> for ApiError {
    fn from(violation: ProjectKeyViolation) -> Self {
        unprocessable(match violation {
            ProjectKeyViolation::TooShort => "project_key_too_short",
            ProjectKeyViolation::TooLong => "project_key_too_long",
            ProjectKeyViolation::InvalidCharacter => "project_key_invalid_character",
            ProjectKeyViolation::StartsWithDigit => "project_key_starts_with_digit",
        })
    }
}

impl From<CreateProjectError> for ApiError {
    fn from(error: CreateProjectError) -> Self {
        match error {
            CreateProjectError::NotAllowed => Self::not_allowed(),
            CreateProjectError::Name(violation) => violation.into(),
            CreateProjectError::Key(violation) => violation.into(),
            CreateProjectError::KeyTaken => conflict("project_key_taken"),
            CreateProjectError::CodeGeneration(error) => error.into(),
            CreateProjectError::Storage(error) => error.into(),
        }
    }
}

impl From<ProjectDescriptionViolation> for ApiError {
    fn from(violation: ProjectDescriptionViolation) -> Self {
        unprocessable(match violation {
            ProjectDescriptionViolation::TooLong => "project_description_too_long",
            ProjectDescriptionViolation::InvalidCharacter => {
                "project_description_invalid_character"
            }
        })
    }
}

impl From<EditProjectError> for ApiError {
    fn from(error: EditProjectError) -> Self {
        match error {
            EditProjectError::NotAllowed => Self::not_allowed(),
            EditProjectError::NotFound => project_not_found(),
            EditProjectError::Name(violation) => violation.into(),
            EditProjectError::Key(violation) => violation.into(),
            EditProjectError::Description(violation) => violation.into(),
            EditProjectError::KeyTaken => conflict("project_key_taken"),
            EditProjectError::Changed => changed_meanwhile(),
            EditProjectError::Storage(error) => error.into(),
        }
    }
}

impl From<ChangeProjectRulesError> for ApiError {
    fn from(error: ChangeProjectRulesError) -> Self {
        match error {
            ChangeProjectRulesError::NotAllowed => Self::not_allowed(),
            ChangeProjectRulesError::NotFound => project_not_found(),
            ChangeProjectRulesError::Changed => changed_meanwhile(),
            ChangeProjectRulesError::Storage(error) => error.into(),
        }
    }
}

impl From<DeleteProjectError> for ApiError {
    fn from(error: DeleteProjectError) -> Self {
        match error {
            DeleteProjectError::NotAllowed => Self::not_allowed(),
            DeleteProjectError::NotFound => project_not_found(),
            DeleteProjectError::Changed => changed_meanwhile(),
            DeleteProjectError::Storage(error) => error.into(),
        }
    }
}

impl From<ListMyProjectsError> for ApiError {
    fn from(error: ListMyProjectsError) -> Self {
        match error {
            ListMyProjectsError::NotAllowed => Self::not_allowed(),
            ListMyProjectsError::Storage(error) => error.into(),
        }
    }
}

impl From<OpenProjectError> for ApiError {
    fn from(error: OpenProjectError) -> Self {
        match error {
            OpenProjectError::NotAllowed => Self::not_allowed(),
            OpenProjectError::NotFound => project_not_found(),
            OpenProjectError::Storage(error) => error.into(),
        }
    }
}

impl From<ListProjectMembersError> for ApiError {
    fn from(error: ListProjectMembersError) -> Self {
        match error {
            ListProjectMembersError::NotAllowed => Self::not_allowed(),
            ListProjectMembersError::NotFound => project_not_found(),
            ListProjectMembersError::Storage(error) => error.into(),
        }
    }
}

impl From<AddProjectMemberError> for ApiError {
    fn from(error: AddProjectMemberError) -> Self {
        match error {
            AddProjectMemberError::NotAllowed => Self::not_allowed(),
            AddProjectMemberError::NotFound => project_not_found(),
            AddProjectMemberError::NotInOrganization => {
                unprocessable("account_not_in_organization")
            }
            AddProjectMemberError::AlreadyMember => conflict("already_project_member"),
            AddProjectMemberError::Changed => changed_meanwhile(),
            AddProjectMemberError::Storage(error) => error.into(),
        }
    }
}

impl From<ChangeProjectMemberRoleError> for ApiError {
    fn from(error: ChangeProjectMemberRoleError) -> Self {
        match error {
            ChangeProjectMemberRoleError::NotAllowed => Self::not_allowed(),
            ChangeProjectMemberRoleError::NotFound => project_not_found(),
            ChangeProjectMemberRoleError::NotMember => project_member_not_found(),
            ChangeProjectMemberRoleError::SameRole => conflict("same_project_role"),
            ChangeProjectMemberRoleError::LastAdmin => conflict("last_project_admin"),
            ChangeProjectMemberRoleError::Changed => changed_meanwhile(),
            ChangeProjectMemberRoleError::Storage(error) => error.into(),
        }
    }
}

impl From<RemoveProjectMemberError> for ApiError {
    fn from(error: RemoveProjectMemberError) -> Self {
        match error {
            RemoveProjectMemberError::NotAllowed => Self::not_allowed(),
            RemoveProjectMemberError::NotFound => project_not_found(),
            RemoveProjectMemberError::NotMember => project_member_not_found(),
            RemoveProjectMemberError::LastAdmin => conflict("last_project_admin"),
            RemoveProjectMemberError::Changed => changed_meanwhile(),
            RemoveProjectMemberError::Storage(error) => error.into(),
        }
    }
}

impl From<ViewProjectCodeError> for ApiError {
    fn from(error: ViewProjectCodeError) -> Self {
        match error {
            ViewProjectCodeError::NotAllowed => Self::not_allowed(),
            ViewProjectCodeError::NotFound => project_not_found(),
            ViewProjectCodeError::Storage(error) => error.into(),
        }
    }
}

impl From<RegenerateProjectCodeError> for ApiError {
    fn from(error: RegenerateProjectCodeError) -> Self {
        match error {
            RegenerateProjectCodeError::NotAllowed => Self::not_allowed(),
            RegenerateProjectCodeError::NotFound => project_not_found(),
            RegenerateProjectCodeError::Changed => changed_meanwhile(),
            RegenerateProjectCodeError::CodeGeneration(error) => error.into(),
            RegenerateProjectCodeError::Storage(error) => error.into(),
        }
    }
}

impl From<ListOrganizationProjectsError> for ApiError {
    fn from(error: ListOrganizationProjectsError) -> Self {
        match error {
            ListOrganizationProjectsError::NotAllowed => Self::not_allowed(),
            ListOrganizationProjectsError::Storage(error) => error.into(),
        }
    }
}

impl From<BecomeProjectAdminError> for ApiError {
    fn from(error: BecomeProjectAdminError) -> Self {
        match error {
            BecomeProjectAdminError::NotAllowed => Self::not_allowed(),
            BecomeProjectAdminError::NotFound => project_not_found(),
            BecomeProjectAdminError::AlreadyAdmin => conflict("already_project_admin"),
            BecomeProjectAdminError::Changed => changed_meanwhile(),
            BecomeProjectAdminError::Storage(error) => error.into(),
        }
    }
}

impl From<JoinProjectWithCodeError> for ApiError {
    fn from(error: JoinProjectWithCodeError) -> Self {
        match error {
            JoinProjectWithCodeError::NotAllowed => Self::not_allowed(),
            // The same answer for a code that does not exist, that is of
            // another organization or that was regenerated (D33).
            JoinProjectWithCodeError::WrongCode => unprocessable("invalid_project_code"),
            JoinProjectWithCodeError::AlreadyMember => conflict("already_project_member"),
            JoinProjectWithCodeError::Removed => {
                Self::new(StatusCode::FORBIDDEN, "removed_from_project")
            }
            JoinProjectWithCodeError::Changed => changed_meanwhile(),
            JoinProjectWithCodeError::Storage(error) => error.into(),
        }
    }
}

// --- Workflow (E5-1, D38) ---

impl From<WorkflowStorageError> for ApiError {
    fn from(error: WorkflowStorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

/// The workflow of a project that exists is not prepared yet: the reaction
/// to `ProjectCreated` has not run (D37). Asking again in a moment works.
fn workflow_not_prepared() -> ApiError {
    conflict("workflow_not_prepared")
}

pub(crate) fn status_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "status_not_found")
}

/// A mode the board does not have: only `sprint` and `kanban` (E5-3).
pub(crate) fn unknown_board_mode() -> ApiError {
    unprocessable("unknown_board_mode")
}

/// A group the workflow does not have: only `to_do`, `in_progress` and
/// `done`.
pub(crate) fn unknown_status_category() -> ApiError {
    unprocessable("unknown_status_category")
}

impl From<WorkflowViolation> for ApiError {
    fn from(violation: WorkflowViolation) -> Self {
        match violation {
            WorkflowViolation::Name(StatusNameViolation::Empty) => {
                unprocessable("status_name_missing")
            }
            WorkflowViolation::Name(StatusNameViolation::TooLong) => {
                unprocessable("status_name_too_long")
            }
            WorkflowViolation::Name(StatusNameViolation::InvalidCharacter) => {
                unprocessable("status_name_invalid_character")
            }
            WorkflowViolation::NameTaken => conflict("status_name_taken"),
            WorkflowViolation::StatusNotFound => status_not_found(),
            WorkflowViolation::CategoryLeftEmpty(_) => unprocessable("status_group_left_empty"),
            WorkflowViolation::IsDefaultDone => unprocessable("default_done_status"),
            WorkflowViolation::NotDone => unprocessable("status_not_done"),
            WorkflowViolation::AlreadyDefaultDone => conflict("already_default_done"),
            WorkflowViolation::SameName => conflict("same_status_name"),
            WorkflowViolation::SameCategory => conflict("same_status_category"),
            WorkflowViolation::IncompleteOrder => unprocessable("incomplete_status_order"),
            WorkflowViolation::SameOrder => conflict("same_status_order"),
            WorkflowViolation::SplitColumn => unprocessable("column_split"),
            WorkflowViolation::ColumnName(StatusNameViolation::Empty) => {
                unprocessable("column_name_missing")
            }
            WorkflowViolation::ColumnName(StatusNameViolation::TooLong) => {
                unprocessable("column_name_too_long")
            }
            WorkflowViolation::ColumnName(StatusNameViolation::InvalidCharacter) => {
                unprocessable("column_name_invalid_character")
            }
            WorkflowViolation::EmptyColumn => unprocessable("column_without_statuses"),
            WorkflowViolation::ColumnLimitOutOfRange => unprocessable("column_limit_out_of_range"),
            WorkflowViolation::SameColumns => conflict("columns_unchanged"),
            WorkflowViolation::SameBoardMode => conflict("board_mode_unchanged"),
            // Neither renamed, nor regrouped, nor the default done while
            // it is being removed (D42).
            WorkflowViolation::StatusRetiring => conflict("status_retiring"),
            // The removal ended meanwhile: the workflow changed (D42).
            WorkflowViolation::NotRetiring => changed_meanwhile(),
        }
    }
}

impl From<ViewWorkflowError> for ApiError {
    fn from(error: ViewWorkflowError) -> Self {
        match error {
            ViewWorkflowError::NotAllowed => Self::not_allowed(),
            ViewWorkflowError::NotFound => project_not_found(),
            ViewWorkflowError::NotPrepared => workflow_not_prepared(),
            ViewWorkflowError::Storage(error) => error.into(),
        }
    }
}

impl From<ConfigureWorkflowError> for ApiError {
    fn from(error: ConfigureWorkflowError) -> Self {
        match error {
            ConfigureWorkflowError::NotAllowed => Self::not_allowed(),
            ConfigureWorkflowError::NotFound => project_not_found(),
            ConfigureWorkflowError::NotPrepared => workflow_not_prepared(),
            ConfigureWorkflowError::Violation(violation) => violation.into(),
            ConfigureWorkflowError::Changed => changed_meanwhile(),
            // Move its issues first (E4-3, D40, D42).
            ConfigureWorkflowError::StatusHasIssues => conflict("status_has_issues"),
            ConfigureWorkflowError::SprintActive => conflict("sprint_active"),
            ConfigureWorkflowError::Storage(error) => error.into(),
        }
    }
}

// --- Planning (E6-1) ---

impl From<PlanningStorageError> for ApiError {
    fn from(error: PlanningStorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

impl From<SprintViolation> for ApiError {
    fn from(violation: SprintViolation) -> Self {
        match violation {
            SprintViolation::NameMissing => unprocessable("sprint_name_missing"),
            SprintViolation::NameTooLong => unprocessable("sprint_name_too_long"),
            SprintViolation::GoalTooLong => unprocessable("sprint_goal_too_long"),
            SprintViolation::NameInvalidCharacter => unprocessable("sprint_name_invalid_character"),
            SprintViolation::GoalInvalidCharacter => unprocessable("sprint_goal_invalid_character"),
            SprintViolation::DateMalformed => unprocessable("sprint_date_malformed"),
            SprintViolation::DatesReversed => unprocessable("sprint_dates_reversed"),
            SprintViolation::SprintClosed => conflict("sprint_closed"),
            SprintViolation::SprintAlreadyActive => conflict("sprint_already_active"),
            SprintViolation::DatesRequired => unprocessable("sprint_dates_required"),
            // E6-3, D56.
            SprintViolation::SprintNotActive => conflict("sprint_not_active"),
        }
    }
}

pub(crate) fn sprint_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "sprint_not_found")
}

impl From<CreateSprintError> for ApiError {
    fn from(error: CreateSprintError) -> Self {
        match error {
            CreateSprintError::NotAllowed => Self::not_allowed(),
            CreateSprintError::NotFound => project_not_found(),
            CreateSprintError::Violation(violation) => violation.into(),
            CreateSprintError::Storage(error) => error.into(),
        }
    }
}

impl From<EditSprintError> for ApiError {
    fn from(error: EditSprintError) -> Self {
        match error {
            EditSprintError::NotAllowed => Self::not_allowed(),
            EditSprintError::NotFound => project_not_found(),
            EditSprintError::SprintNotFound => sprint_not_found(),
            EditSprintError::Violation(violation) => violation.into(),
            EditSprintError::ChangedMeanwhile => changed_meanwhile(),
            EditSprintError::Storage(error) => error.into(),
        }
    }
}

impl From<StartSprintError> for ApiError {
    fn from(error: StartSprintError) -> Self {
        match error {
            StartSprintError::NotAllowed => Self::not_allowed(),
            StartSprintError::NotFound => project_not_found(),
            StartSprintError::SprintNotFound => sprint_not_found(),
            StartSprintError::Violation(violation) => violation.into(),
            StartSprintError::ChangedMeanwhile => changed_meanwhile(),
            StartSprintError::AnotherSprintActive => conflict("another_sprint_active"),
            StartSprintError::BoardWithoutSprints => conflict("board_without_sprints"),
            StartSprintError::Storage(error) => error.into(),
        }
    }
}

impl From<CloseSprintError> for ApiError {
    fn from(error: CloseSprintError) -> Self {
        match error {
            CloseSprintError::NotAllowed => Self::not_allowed(),
            CloseSprintError::NotFound => project_not_found(),
            CloseSprintError::SprintNotFound => sprint_not_found(),
            CloseSprintError::Violation(violation) => violation.into(),
            CloseSprintError::ChangedMeanwhile => changed_meanwhile(),
            CloseSprintError::DestinationNotPlanned => unprocessable("destination_not_planned"),
            CloseSprintError::Storage(error) => error.into(),
        }
    }
}

impl From<VersionViolation> for ApiError {
    fn from(violation: VersionViolation) -> Self {
        match violation {
            VersionViolation::NameMissing => unprocessable("version_name_missing"),
            VersionViolation::NameTooLong => unprocessable("version_name_too_long"),
            VersionViolation::NameInvalidCharacter => {
                unprocessable("version_name_invalid_character")
            }
            VersionViolation::DescriptionTooLong => unprocessable("version_description_too_long"),
            VersionViolation::DescriptionInvalidCharacter => {
                unprocessable("version_description_invalid_character")
            }
            VersionViolation::DateMalformed => unprocessable("version_date_malformed"),
            VersionViolation::Released => version_released(),
        }
    }
}

/// No version of the project has that identifier (E7-1, D84).
fn version_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "version_not_found")
}

/// The version is released: it is final and takes no more issues (D84).
fn version_released() -> ApiError {
    conflict("version_released")
}

impl From<VersionError> for ApiError {
    fn from(error: VersionError) -> Self {
        match error {
            VersionError::NotAllowed => Self::not_allowed(),
            VersionError::NotFound => project_not_found(),
            VersionError::VersionNotFound => version_not_found(),
            VersionError::Violation(violation) => violation.into(),
            VersionError::NameTaken => conflict("version_name_taken"),
            VersionError::ChangedMeanwhile => changed_meanwhile(),
            VersionError::OpenIssues => conflict("version_has_open_issues"),
            VersionError::DestinationNotUnreleased => unprocessable("destination_not_unreleased"),
            VersionError::Storage(error) => error.into(),
        }
    }
}

impl From<ListSprintsError> for ApiError {
    fn from(error: ListSprintsError) -> Self {
        match error {
            ListSprintsError::NotAllowed => Self::not_allowed(),
            ListSprintsError::NotFound => project_not_found(),
            ListSprintsError::Storage(error) => error.into(),
        }
    }
}

// --- Issues (E4-1, D43) ---

impl From<IssueStorageError> for ApiError {
    fn from(error: IssueStorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

/// A type of issue the API does not know: only `epic`, `story`, `task`,
/// `bug` and `subtask`.
pub(crate) fn unknown_issue_type() -> ApiError {
    unprocessable("unknown_issue_type")
}

/// The parent is not an issue of the project (or not a UUID): one of
/// another project is not found either (D40).
pub(crate) fn parent_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "parent_not_found")
}

impl From<IssueViolation> for ApiError {
    fn from(violation: IssueViolation) -> Self {
        match violation {
            IssueViolation::Title(TitleViolation::Empty) => unprocessable("issue_title_missing"),
            IssueViolation::Title(TitleViolation::TooLong) => unprocessable("issue_title_too_long"),
            IssueViolation::Title(TitleViolation::InvalidCharacter) => {
                unprocessable("issue_title_invalid_character")
            }
            IssueViolation::DescriptionInvalidCharacter => {
                unprocessable("issue_description_invalid_character")
            }
            IssueViolation::SubtaskWithoutParent => unprocessable("subtask_without_parent"),
            IssueViolation::SubtaskParentNotAllowed => unprocessable("subtask_parent_not_allowed"),
            IssueViolation::EpicWithParent => unprocessable("epic_with_parent"),
            IssueViolation::ParentNotEpic => unprocessable("parent_not_epic"),
            IssueViolation::ParentNotFound => parent_not_found(),
            // E4-2.
            IssueViolation::EpicWithPoints => unprocessable("epic_with_points"),
            IssueViolation::StartAfterDue => unprocessable("start_after_due"),
            // E6-2, D55.
            IssueViolation::EpicWithSprint => unprocessable("epic_with_sprint"),
            IssueViolation::SubtaskWithSprint => unprocessable("subtask_with_sprint"),
            IssueViolation::SprintNotFound => sprint_not_found(),
            // E7-1, D84.
            IssueViolation::SubtaskWithVersion => unprocessable("subtask_with_version"),
            IssueViolation::VersionNotFound => version_not_found(),
            // E4-9, D78.
            IssueViolation::BlockedByItself => unprocessable("blocked_by_itself"),
            IssueViolation::BlockerNotFound => {
                Self::new(StatusCode::NOT_FOUND, "blocker_not_found")
            }
            IssueViolation::TooManyBlockers => unprocessable("too_many_blockers"),
            IssueViolation::BlockedInCircle => unprocessable("blocked_in_circle"),
            IssueViolation::Label(LabelViolation::Empty) => unprocessable("label_empty"),
            IssueViolation::Label(LabelViolation::TooLong) => unprocessable("label_too_long"),
            IssueViolation::Label(LabelViolation::TooMany) => unprocessable("too_many_labels"),
            IssueViolation::Label(LabelViolation::Repeated) => unprocessable("label_repeated"),
            IssueViolation::Label(LabelViolation::InvalidCharacter) => {
                unprocessable("label_invalid_character")
            }
            IssueViolation::Date(DateViolation::Malformed) => unprocessable("invalid_date"),
        }
    }
}

/// No issue of the project has that identifier (E4-2).
pub(crate) fn issue_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "issue_not_found")
}

/// The issue has no file with that identifier, or not any more (E4-6).
pub(crate) fn attachment_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "attachment_not_found")
}

impl From<AttachmentError> for ApiError {
    fn from(error: AttachmentError) -> Self {
        use AttachmentViolation as V;
        match error {
            AttachmentError::NotAllowed => Self::not_allowed(),
            AttachmentError::NotFound => project_not_found(),
            AttachmentError::IssueNotFound => issue_not_found(),
            AttachmentError::AttachmentNotFound => attachment_not_found(),
            AttachmentError::TooMany => Self::new(StatusCode::CONFLICT, "too_many_attachments"),
            AttachmentError::OrganizationFull => {
                Self::new(StatusCode::CONFLICT, "organization_attachments_full")
            }
            AttachmentError::Violation(violation) => match violation {
                V::NameMissing => unprocessable("attachment_name_missing"),
                V::NameTooLong => unprocessable("attachment_name_too_long"),
                V::NameInvalid => unprocessable("attachment_name_invalid"),
                V::Empty => unprocessable("attachment_empty"),
                V::TooLarge => Self::payload_too_large(),
            },
            AttachmentError::Storage(error) => error.into(),
        }
    }
}

impl From<AddCommentError> for ApiError {
    fn from(error: AddCommentError) -> Self {
        match error {
            AddCommentError::NotAllowed => Self::not_allowed(),
            AddCommentError::NotFound => project_not_found(),
            AddCommentError::IssueNotFound => issue_not_found(),
            AddCommentError::Violation(CommentViolation::Empty) => {
                unprocessable("comment_body_missing")
            }
            AddCommentError::Violation(CommentViolation::TooLong) => {
                unprocessable("comment_body_too_long")
            }
            AddCommentError::Violation(CommentViolation::InvalidCharacter) => {
                unprocessable("comment_body_invalid_character")
            }
            AddCommentError::Storage(error) => error.into(),
        }
    }
}

impl From<ListIssueCommentsError> for ApiError {
    fn from(error: ListIssueCommentsError) -> Self {
        match error {
            ListIssueCommentsError::NotAllowed => Self::not_allowed(),
            ListIssueCommentsError::NotFound => project_not_found(),
            ListIssueCommentsError::IssueNotFound => issue_not_found(),
            ListIssueCommentsError::Storage(error) => error.into(),
        }
    }
}

impl From<WatchIssueError> for ApiError {
    fn from(error: WatchIssueError) -> Self {
        match error {
            WatchIssueError::NotAllowed => Self::not_allowed(),
            WatchIssueError::NotFound => project_not_found(),
            WatchIssueError::IssueNotFound => issue_not_found(),
            WatchIssueError::Storage(error) => error.into(),
        }
    }
}

impl From<UnwatchIssueError> for ApiError {
    fn from(error: UnwatchIssueError) -> Self {
        match error {
            UnwatchIssueError::NotAllowed => Self::not_allowed(),
            UnwatchIssueError::NotFound => project_not_found(),
            UnwatchIssueError::IssueNotFound => issue_not_found(),
            UnwatchIssueError::Storage(error) => error.into(),
        }
    }
}

impl From<ListIssueWatchersError> for ApiError {
    fn from(error: ListIssueWatchersError) -> Self {
        match error {
            ListIssueWatchersError::NotAllowed => Self::not_allowed(),
            ListIssueWatchersError::NotFound => project_not_found(),
            ListIssueWatchersError::IssueNotFound => issue_not_found(),
            ListIssueWatchersError::Storage(error) => error.into(),
        }
    }
}

impl From<ListIssueHistoryError> for ApiError {
    fn from(error: ListIssueHistoryError) -> Self {
        match error {
            ListIssueHistoryError::NotAllowed => Self::not_allowed(),
            ListIssueHistoryError::NotFound => project_not_found(),
            ListIssueHistoryError::IssueNotFound => issue_not_found(),
            ListIssueHistoryError::Storage(error) => error.into(),
        }
    }
}

/// The API does not know that priority: only `lowest`, `low`, `medium`,
/// `high` and `highest` (E4-2).
pub(crate) fn unknown_priority() -> ApiError {
    unprocessable("unknown_priority")
}

impl From<BulkError> for ApiError {
    fn from(error: BulkError) -> Self {
        match error {
            BulkError::NotAllowed => Self::not_allowed(),
            BulkError::NotFound => project_not_found(),
            BulkError::NoIssues => unprocessable("no_issues"),
            BulkError::TooMany => unprocessable("too_many_issues"),
            BulkError::NoChange => unprocessable("no_change"),
            BulkError::Storage(error) => error.into(),
        }
    }
}

/// Why one issue of many was refused: the same answer as on its own.
impl From<BulkFailure> for ApiError {
    fn from(failure: BulkFailure) -> Self {
        match failure {
            BulkFailure::Edit(error) => error.into(),
            BulkFailure::Move(error) => error.into(),
            BulkFailure::Delete(error) => error.into(),
        }
    }
}

impl From<EditIssueError> for ApiError {
    fn from(error: EditIssueError) -> Self {
        match error {
            EditIssueError::NotAllowed => Self::not_allowed(),
            EditIssueError::NotFound => project_not_found(),
            EditIssueError::IssueNotFound => issue_not_found(),
            // The account may not write in the project (E4-2).
            EditIssueError::AssigneeNotAllowed => unprocessable("assignee_not_allowed"),
            EditIssueError::Violation(violation) => violation.into(),
            EditIssueError::ChangedMeanwhile => changed_meanwhile(),
            EditIssueError::SprintClosed => conflict("sprint_closed"),
            EditIssueError::VersionReleased => version_released(),
            EditIssueError::Storage(error) => error.into(),
        }
    }
}

impl From<DeleteIssueError> for ApiError {
    fn from(error: DeleteIssueError) -> Self {
        match error {
            DeleteIssueError::NotAllowed => Self::not_allowed(),
            DeleteIssueError::NotFound => project_not_found(),
            DeleteIssueError::IssueNotFound => issue_not_found(),
            // Its children have to go first (D48).
            DeleteIssueError::HasChildren => conflict("issue_has_children"),
            DeleteIssueError::Storage(error) => error.into(),
        }
    }
}

impl From<TransitionIssueError> for ApiError {
    fn from(error: TransitionIssueError) -> Self {
        match error {
            TransitionIssueError::NotAllowed => Self::not_allowed(),
            TransitionIssueError::NotFound => project_not_found(),
            TransitionIssueError::IssueNotFound => issue_not_found(),
            TransitionIssueError::StatusNotFound => status_not_found(),
            // The status it goes to is being removed (D42, D47).
            TransitionIssueError::StatusRetiring => conflict("status_retiring"),
            // Someone else moved the issue meanwhile (D47).
            TransitionIssueError::ChangedMeanwhile => changed_meanwhile(),
            // There is no available position between the requested neighbours (D54).
            TransitionIssueError::RankExhausted => conflict("rank_exhausted"),
            TransitionIssueError::Storage(error) => error.into(),
        }
    }
}

impl From<RankIssueError> for ApiError {
    fn from(error: RankIssueError) -> Self {
        match error {
            RankIssueError::NotAllowed => Self::not_allowed(),
            RankIssueError::NotFound => project_not_found(),
            RankIssueError::IssueNotFound => issue_not_found(),
            // An epic or a subtask is not ordered in the backlog view (D57).
            RankIssueError::NotInPlan => unprocessable("issue_not_in_backlog"),
            // The neighbour is not in the same sprint, or in the backlog
            // like the issue, or the issue changed meanwhile (D57).
            RankIssueError::ChangedMeanwhile => changed_meanwhile(),
            // There is no available position between the requested neighbours (D54).
            RankIssueError::RankExhausted => conflict("rank_exhausted"),
            RankIssueError::Storage(error) => error.into(),
        }
    }
}

impl From<CreateIssueError> for ApiError {
    fn from(error: CreateIssueError) -> Self {
        match error {
            CreateIssueError::NotAllowed => Self::not_allowed(),
            CreateIssueError::NotFound => project_not_found(),
            CreateIssueError::NotPrepared => workflow_not_prepared(),
            CreateIssueError::Violation(violation) => violation.into(),
            // Its initial status was retired meanwhile (D42).
            CreateIssueError::WorkflowChanged => changed_meanwhile(),
            CreateIssueError::Storage(error) => error.into(),
        }
    }
}

impl From<ListIssuesError> for ApiError {
    fn from(error: ListIssuesError) -> Self {
        match error {
            ListIssuesError::NotAllowed => Self::not_allowed(),
            ListIssuesError::NotFound => project_not_found(),
            ListIssuesError::Storage(error) => error.into(),
        }
    }
}

pub(crate) fn unknown_use() -> ApiError {
    unprocessable("workspace_use_unknown")
}

pub(crate) fn unknown_plugin() -> ApiError {
    unprocessable("plugin_unknown")
}

/// The project is not connected with that repository (E12-1).
pub(crate) fn repository_not_connected() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "github_repository_not_connected")
}

fn plugin_not_chosen() -> ApiError {
    ApiError::new(StatusCode::FORBIDDEN, "plugin_not_chosen")
}

/// The program of the plugin is not on this computer (E11-5).
fn plugin_not_downloaded() -> ApiError {
    conflict("plugin_not_downloaded")
}

impl From<GitHubStorageError> for ApiError {
    fn from(error: GitHubStorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

impl From<ListRepositoriesError> for ApiError {
    fn from(error: ListRepositoriesError) -> Self {
        match error {
            ListRepositoriesError::NotAllowed => Self::not_allowed(),
            ListRepositoriesError::ProjectNotFound => project_not_found(),
            ListRepositoriesError::Storage(error) => error.into(),
        }
    }
}

impl From<ConnectError> for ApiError {
    fn from(error: ConnectError) -> Self {
        match error {
            ConnectError::NotAllowed => Self::not_allowed(),
            ConnectError::ProjectNotFound => project_not_found(),
            ConnectError::PluginOff => plugin_not_chosen(),
            ConnectError::InvalidName => unprocessable("github_name_invalid"),
            ConnectError::InvalidToken => unprocessable("github_token_invalid"),
            ConnectError::NoKey => conflict("github_no_secret_key"),
            ConnectError::TooMany => conflict("github_too_many_repositories"),
            ConnectError::GitHub(GitHubError::TokenRefused) => {
                unprocessable("github_token_refused")
            }
            ConnectError::GitHub(GitHubError::RepositoryNotFound) => {
                unprocessable("github_repository_not_found")
            }
            ConnectError::GitHub(GitHubError::RateLimited) => {
                Self::new(StatusCode::BAD_GATEWAY, "github_rate_limited")
            }
            ConnectError::GitHub(GitHubError::NotDownloaded) => plugin_not_downloaded(),
            ConnectError::GitHub(GitHubError::Unreachable(detail)) => {
                tracing::warn!(error.message = %detail, "GitHub did not answer");
                Self::new(StatusCode::BAD_GATEWAY, "github_unreachable")
            }
            ConnectError::Storage(error) => error.into(),
        }
    }
}

impl From<DisconnectError> for ApiError {
    fn from(error: DisconnectError) -> Self {
        match error {
            DisconnectError::NotAllowed => Self::not_allowed(),
            DisconnectError::ProjectNotFound => project_not_found(),
            DisconnectError::RepositoryNotFound => repository_not_connected(),
            DisconnectError::Storage(error) => error.into(),
        }
    }
}

impl From<SyncError> for ApiError {
    fn from(error: SyncError) -> Self {
        match error {
            SyncError::NotAllowed => Self::not_allowed(),
            SyncError::ProjectNotFound => project_not_found(),
            SyncError::PluginOff => plugin_not_chosen(),
            SyncError::RepositoryNotFound => repository_not_connected(),
            SyncError::Storage(error) => error.into(),
        }
    }
}

impl From<IssueGitHubError> for ApiError {
    fn from(error: IssueGitHubError) -> Self {
        match error {
            IssueGitHubError::IssueNotFound => issue_not_found(),
            IssueGitHubError::Storage(error) => error.into(),
        }
    }
}

/// More notifications than a bell shows (E9-2).
pub(crate) fn too_many_notifications() -> ApiError {
    unprocessable("notifications_too_many")
}

impl From<BellError> for ApiError {
    fn from(error: BellError) -> Self {
        match error {
            BellError::NotAllowed => Self::not_allowed(),
            BellError::Storage(error) => Self::internal(format!("storage: {}", error.message)),
        }
    }
}

impl From<PreferenceError> for ApiError {
    fn from(error: PreferenceError) -> Self {
        match error {
            PreferenceError::NotAllowed => Self::not_allowed(),
            PreferenceError::Off => plugin_not_chosen(),
            PreferenceError::Storage(error) => {
                Self::internal(format!("storage: {}", error.message))
            }
        }
    }
}

impl From<SelectionViolation> for ApiError {
    fn from(violation: SelectionViolation) -> Self {
        unprocessable(match violation {
            SelectionViolation::Needs { .. } => "plugin_needs_another",
            SelectionViolation::OnlyForTeams(_) => "plugin_only_for_teams",
        })
    }
}

impl From<PluginsStorageError> for ApiError {
    fn from(error: PluginsStorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

impl From<ViewPluginsError> for ApiError {
    fn from(error: ViewPluginsError) -> Self {
        match error {
            ViewPluginsError::NotAllowed => Self::not_allowed(),
            ViewPluginsError::Storage(error) => error.into(),
        }
    }
}

impl From<ChoosePluginsError> for ApiError {
    fn from(error: ChoosePluginsError) -> Self {
        match error {
            ChoosePluginsError::NotAllowed => Self::not_allowed(),
            ChoosePluginsError::NotInstalled(_) => unprocessable("plugin_not_installed"),
            ChoosePluginsError::ChangedMeanwhile => changed_meanwhile(),
            ChoosePluginsError::Storage(error) => error.into(),
        }
    }
}

impl From<DownloadPluginError> for ApiError {
    fn from(error: DownloadPluginError) -> Self {
        match error {
            DownloadPluginError::NotAllowed => Self::not_allowed(),
            DownloadPluginError::NotChosen => plugin_not_chosen(),
            DownloadPluginError::Download(DownloadError::Unreachable(detail)) => {
                tracing::warn!(error.message = %detail, "a plugin could not be downloaded");
                Self::new(StatusCode::BAD_GATEWAY, "plugin_download_failed")
            }
            DownloadPluginError::Download(DownloadError::NotTrusted) => {
                tracing::warn!("the plugin downloaded was not signed by Ceiba");
                Self::new(StatusCode::BAD_GATEWAY, "plugin_not_trusted")
            }
            DownloadPluginError::Download(DownloadError::Storage(error))
            | DownloadPluginError::Storage(error) => error.into(),
        }
    }
}

impl From<ErasePluginDataError> for ApiError {
    fn from(error: ErasePluginDataError) -> Self {
        match error {
            ErasePluginDataError::NotAllowed => Self::not_allowed(),
            ErasePluginDataError::InUse => Self::new(StatusCode::CONFLICT, "plugin_in_use"),
            ErasePluginDataError::Storage(error) => error.into(),
        }
    }
}

impl From<ViewProjectPluginsError> for ApiError {
    fn from(error: ViewProjectPluginsError) -> Self {
        match error {
            ViewProjectPluginsError::NotAllowed => Self::not_allowed(),
            ViewProjectPluginsError::ProjectNotFound => project_not_found(),
            ViewProjectPluginsError::Storage(error) => error.into(),
        }
    }
}

impl From<TurnProjectPluginError> for ApiError {
    fn from(error: TurnProjectPluginError) -> Self {
        match error {
            TurnProjectPluginError::NotAllowed => Self::not_allowed(),
            TurnProjectPluginError::ProjectNotFound => project_not_found(),
            TurnProjectPluginError::NotPerProject => unprocessable("plugin_not_per_project"),
            TurnProjectPluginError::NotChosen => plugin_not_chosen(),
            TurnProjectPluginError::Storage(error) => error.into(),
        }
    }
}

pub(crate) fn unknown_access_level() -> ApiError {
    unprocessable("access_level_unknown")
}

pub(crate) fn access_token_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "access_token_not_found")
}

impl From<CreateAccessTokenError> for ApiError {
    fn from(error: CreateAccessTokenError) -> Self {
        match error {
            CreateAccessTokenError::NotAllowed => Self::not_allowed(),
            CreateAccessTokenError::Name(InvalidAccessTokenName) => {
                unprocessable("access_token_name_invalid")
            }
            CreateAccessTokenError::Security(error) => error.into(),
            CreateAccessTokenError::Storage(error) => error.into(),
        }
    }
}

impl From<RevokeAccessTokenError> for ApiError {
    fn from(error: RevokeAccessTokenError) -> Self {
        match error {
            RevokeAccessTokenError::NotYourToken => access_token_not_found(),
            RevokeAccessTokenError::Storage(error) => error.into(),
        }
    }
}

impl From<AuthenticateAccessTokenError> for ApiError {
    fn from(error: AuthenticateAccessTokenError) -> Self {
        match error {
            AuthenticateAccessTokenError::InvalidToken => Self::invalid_access_token(),
            AuthenticateAccessTokenError::Storage(error) => error.into(),
        }
    }
}

/// The organization does not use the MCP plugin (E14-7).
impl From<ServeError> for ApiError {
    fn from(error: ServeError) -> Self {
        match error {
            ServeError::NotChosen => plugin_not_chosen(),
            ServeError::Storage(error) => Self::internal(format!("storage: {}", error.message)),
        }
    }
}

pub(crate) fn unknown_provider() -> ApiError {
    unprocessable("ai_provider_unknown")
}

pub(crate) fn unknown_model() -> ApiError {
    unprocessable("ai_model_unknown")
}

/// The turns of a conversation are not in order, or an idea in it is none.
pub(crate) fn invalid_conversation() -> ApiError {
    unprocessable("ai_conversation_invalid")
}

impl From<AiStorageError> for ApiError {
    fn from(error: AiStorageError) -> Self {
        Self::internal(format!("storage: {}", error.message))
    }
}

impl From<ProviderError> for ApiError {
    fn from(error: ProviderError) -> Self {
        match error {
            ProviderError::KeyRefused => unprocessable("ai_key_refused"),
            ProviderError::NoCredit => conflict("ai_no_credit"),
            ProviderError::RateLimited => Self::new(StatusCode::BAD_GATEWAY, "ai_rate_limited"),
            ProviderError::Declined => unprocessable("ai_declined"),
            ProviderError::AnswerTooLong => unprocessable("ai_answer_too_long"),
            ProviderError::NotDownloaded => plugin_not_downloaded(),
            ProviderError::Rejected(detail) => {
                tracing::warn!(error.message = %detail, "the AI provider rejected the question");
                conflict("ai_rejected")
            }
            ProviderError::Unavailable(detail) => {
                tracing::warn!(error.message = %detail, "the AI provider did not answer");
                Self::new(StatusCode::BAD_GATEWAY, "ai_unavailable")
            }
        }
    }
}

impl From<ViewAiError> for ApiError {
    fn from(error: ViewAiError) -> Self {
        match error {
            ViewAiError::NotAllowed => Self::not_allowed(),
            ViewAiError::ProjectNotFound => project_not_found(),
            ViewAiError::Storage(error) => error.into(),
        }
    }
}

impl From<ConnectAiError> for ApiError {
    fn from(error: ConnectAiError) -> Self {
        match error {
            ConnectAiError::NotAllowed => Self::not_allowed(),
            ConnectAiError::PluginOff => plugin_not_chosen(),
            ConnectAiError::InvalidKey => unprocessable("ai_key_invalid"),
            ConnectAiError::NoVaultKey => conflict("ai_no_secret_key"),
            ConnectAiError::KeyUnreadable => conflict("ai_key_unreadable"),
            ConnectAiError::Provider(error) => error.into(),
            ConnectAiError::Storage(error) => error.into(),
        }
    }
}

impl From<DisconnectAiError> for ApiError {
    fn from(error: DisconnectAiError) -> Self {
        match error {
            DisconnectAiError::NotAllowed => Self::not_allowed(),
            DisconnectAiError::Storage(error) => error.into(),
        }
    }
}

impl From<AskError> for ApiError {
    fn from(error: AskError) -> Self {
        match error {
            AskError::ProjectNotFound => project_not_found(),
            AskError::PluginOff => plugin_not_chosen(),
            AskError::NotPrepared => workflow_not_prepared(),
            AskError::NotConnected => conflict("ai_not_connected"),
            AskError::KeyUnreadable => conflict("ai_key_unreadable"),
            AskError::Conversation(ConversationViolation::Empty) => {
                unprocessable("ai_question_empty")
            }
            AskError::Conversation(ConversationViolation::TooLong) => {
                unprocessable("ai_question_too_long")
            }
            AskError::Conversation(ConversationViolation::OutOfOrder) => invalid_conversation(),
            AskError::Provider(error) => error.into(),
            AskError::Storage(error) => error.into(),
        }
    }
}

impl From<QueryError> for ApiError {
    fn from(error: QueryError) -> Self {
        unprocessable(match error.problem {
            QueryProblem::TooLong => "query_too_long",
            QueryProblem::Unexpected => "query_unexpected",
            QueryProblem::UnclosedText => "query_unclosed_text",
            QueryProblem::UnknownField => "query_unknown_field",
            QueryProblem::UnknownFunction => "query_unknown_function",
            QueryProblem::UnknownWord => "query_unknown_word",
            QueryProblem::OperatorNotAllowed => "query_operator_not_allowed",
            QueryProblem::InvalidValue => "query_invalid_value",
            QueryProblem::TooComplex => "query_too_complex",
        })
        .pointing_at(Some(error.at), error.term)
    }
}

impl From<UnknownValue> for ApiError {
    fn from(unknown: UnknownValue) -> Self {
        unprocessable("query_unknown_value").pointing_at(None, Some(unknown.term))
    }
}

impl From<ListProjectActivityError> for ApiError {
    fn from(error: ListProjectActivityError) -> Self {
        match error {
            ListProjectActivityError::NotAllowed => Self::not_allowed(),
            ListProjectActivityError::NotFound => project_not_found(),
            ListProjectActivityError::Storage(error) => {
                Self::internal(format!("storage: {}", error.message))
            }
        }
    }
}

impl From<ViewReportsError> for ApiError {
    fn from(error: ViewReportsError) -> Self {
        match error {
            ViewReportsError::NotAllowed => Self::not_allowed(),
            ViewReportsError::NotFound => project_not_found(),
            ViewReportsError::SprintNotFound => sprint_not_found(),
            ViewReportsError::Storage(error) => {
                Self::internal(format!("storage: {}", error.message))
            }
        }
    }
}

impl From<SearchIssuesError> for ApiError {
    fn from(error: SearchIssuesError) -> Self {
        match error {
            SearchIssuesError::NotAllowed => Self::not_allowed(),
            SearchIssuesError::NotFound => project_not_found(),
            SearchIssuesError::Query(error) => error.into(),
            SearchIssuesError::UnknownValue(unknown) => unknown.into(),
            SearchIssuesError::Storage(error) => {
                Self::internal(format!("storage: {}", error.message))
            }
        }
    }
}

impl From<ExportIssuesError> for ApiError {
    fn from(error: ExportIssuesError) -> Self {
        match error {
            ExportIssuesError::NotAllowed => Self::not_allowed(),
            ExportIssuesError::NotFound => project_not_found(),
            ExportIssuesError::Query(error) => error.into(),
            ExportIssuesError::UnknownValue(unknown) => unknown.into(),
            ExportIssuesError::Storage(error) => {
                Self::internal(format!("storage: {}", error.message))
            }
        }
    }
}

impl From<ImportError> for ApiError {
    fn from(error: ImportError) -> Self {
        match error {
            ImportError::NotAllowed => Self::not_allowed(),
            ImportError::NotFound => project_not_found(),
            ImportError::File(FileError::TooLarge) => Self::payload_too_large(),
            ImportError::File(FileError::Empty) => unprocessable("csv_empty"),
            ImportError::File(FileError::Unreadable) => unprocessable("csv_unreadable"),
            ImportError::File(FileError::NoTitleColumn) => unprocessable("csv_no_title_column"),
            ImportError::File(FileError::TooManyRows) => unprocessable("csv_too_many_rows"),
            ImportError::Storage(error) => Self::internal(format!("storage: {}", error.message)),
        }
    }
}

/// The code of why a row of a file was not created (E8-5): that of the
/// error of the issues that says the same, when there is one.
pub(crate) fn row_problem_code(problem: RowProblem) -> &'static str {
    match problem {
        RowProblem::TitleMissing => "issue_title_missing",
        RowProblem::TitleTooLong => "issue_title_too_long",
        RowProblem::DescriptionTooLong => "issue_description_too_long",
        RowProblem::InvalidCharacter => "invalid_character",
        RowProblem::InvalidPoints => "invalid_points",
        RowProblem::PointsNotAllowed => "epic_with_points",
        RowProblem::InvalidDate => "invalid_date",
        RowProblem::StartAfterDue => "start_after_due",
        RowProblem::InvalidLabels => "invalid_labels",
        RowProblem::ParentMissing => "subtask_without_parent",
        RowProblem::ParentNotFound => "parent_not_found",
        RowProblem::ParentNotAllowed => "parent_not_allowed",
        RowProblem::ParentCycle => "parent_cycle",
        RowProblem::ParentFailed => "parent_failed",
        RowProblem::InvalidStatus => "invalid_status",
        RowProblem::AssigneeNotAllowed => "assignee_not_allowed",
        RowProblem::NotAllowed => "not_allowed",
        RowProblem::ChangedMeanwhile => "changed_meanwhile",
        RowProblem::Refused => "refused",
    }
}

impl From<FilterViolation> for ApiError {
    fn from(violation: FilterViolation) -> Self {
        unprocessable(match violation {
            FilterViolation::NameMissing => "filter_name_missing",
            FilterViolation::NameTooLong => "filter_name_too_long",
            FilterViolation::NameInvalidCharacter => "filter_name_invalid_character",
            FilterViolation::ColumnsInvalid => "filter_columns_invalid",
        })
    }
}

impl From<FilterError> for ApiError {
    fn from(error: FilterError) -> Self {
        match error {
            FilterError::NotAllowed => Self::not_allowed(),
            FilterError::NotFound => project_not_found(),
            FilterError::FilterNotFound => filter_not_found(),
            FilterError::Violation(violation) => violation.into(),
            FilterError::Query(error) => error.into(),
            FilterError::TooMany => conflict("too_many_filters"),
            FilterError::ChangedMeanwhile => changed_meanwhile(),
            FilterError::Storage(error) => Self::internal(format!("storage: {}", error.message)),
        }
    }
}

/// No filter of the project the account may see has that identifier, or the
/// identifier is not even a UUID.
pub(crate) fn filter_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "filter_not_found")
}
