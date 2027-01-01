//! Application layer of the identity module: one use case per user story
//! action (input ports) plus the output ports they need.
//!
//! Authorization happens here: every use case that acts on an existing
//! organization receives the actor and the organization, and checks with
//! `OrganizationRole::allows` that the actor's role there allows it.
//! Founding an organization and registering with its team code have
//! neither yet: there is no organization, or no signed-in actor.
//!
//! Other modules never import this module's domain. When they need to know
//! what an account may do in an organization, they ask
//! [`CheckOrganizationPermission`] through a port of their own (D24); to
//! know who its Owner is, [`FindOrganizationOwner`], and whether a member
//! may work in it and since which revision, [`FindMemberStanding`] (D25).

mod access_tokens;
mod authenticate;
mod authorization;
mod change_organization_role;
mod change_password;
mod check_organization_permission;
mod deactivate_account;
mod expel_member;
mod find_local_account;
mod find_member_standing;
mod find_organization_owner;
mod forget_ended_credentials;
mod forget_idle_login_attempts;
mod forget_unused_known_devices;
mod found_another_organization;
mod found_organization;
mod join_organization;
mod leave_organization;
mod list_members;
mod list_my_organizations;
mod list_sessions;
mod log_in;
mod log_out;
mod open_local_workspace;
mod password_attempts;
pub mod ports;
mod reactivate_account;
mod regenerate_team_code;
mod register_with_team_code;
mod rename_organization;
mod reset_password;
mod transfer_ownership;
mod view_my_account;
mod view_server_status;
mod view_team_code;

pub use access_tokens::{
    AccessTokenSummary, AuthenticateAccessToken, AuthenticateAccessTokenError, CreateAccessToken,
    CreateAccessTokenError, CreatedAccessToken, ListAccessTokens, RevokeAccessToken,
    RevokeAccessTokenError, TokenBearer,
};
pub use authenticate::{Authenticate, AuthenticateError, Authenticated};
pub use change_organization_role::{ChangeOrganizationRole, ChangeOrganizationRoleError};
pub use change_password::{
    ChangePassword, ChangePasswordCommand, ChangePasswordError, PasswordChanged,
};
pub use check_organization_permission::CheckOrganizationPermission;
pub use deactivate_account::{DeactivateAccount, DeactivateAccountCommand, DeactivateAccountError};
pub use expel_member::{ExpelMember, ExpelMemberError, ReadmitMember, ReadmitMemberError};
pub use find_local_account::FindLocalAccount;
pub use find_member_standing::{FindMemberStanding, MemberStanding};
pub use find_organization_owner::FindOrganizationOwner;
pub use forget_ended_credentials::{
    ForgetEndedAccessTokens, ForgetEndedPasswordResets, ForgetEndedSessions,
};
pub use forget_idle_login_attempts::ForgetIdleLoginAttempts;
pub use forget_unused_known_devices::ForgetUnusedKnownDevices;
pub use found_another_organization::{
    AnotherOrganization, DEFAULT_MAX_OWNED_ORGANIZATIONS, FoundAnotherOrganization,
    FoundAnotherOrganizationError,
};
pub use found_organization::{
    FoundOrganization, FoundOrganizationCommand, FoundOrganizationError, FoundedOrganization,
};
pub use join_organization::{JoinOrganization, JoinOrganizationError, JoinedOrganization};
pub use leave_organization::{LeaveOrganization, LeaveOrganizationError};
pub use list_members::{ListMembers, ListMembersError, MemberSummary};
pub use list_my_organizations::{ListMyOrganizations, OrganizationSummary};
pub use list_sessions::{ListSessions, SessionSummary};
pub use log_in::{LogIn, LogInCommand, LogInError, LoggedIn};
pub use log_out::{LogOut, LogOutError};
pub use open_local_workspace::{
    OpenLocalWorkspace, OpenLocalWorkspaceCommand, OpenLocalWorkspaceError,
};

pub use reactivate_account::{ReactivateAccount, ReactivateAccountError};
pub use regenerate_team_code::{RegenerateTeamCode, RegenerateTeamCodeError};
pub use register_with_team_code::{
    RegisterWithTeamCode, RegisterWithTeamCodeCommand, RegisterWithTeamCodeError,
};
pub use rename_organization::{RenameOrganization, RenameOrganizationError, RenamedOrganization};
pub use reset_password::{
    CompletePasswordReset, CompletePasswordResetCommand, CompletePasswordResetError,
    IssuePasswordReset, IssuePasswordResetError, IssuedPasswordReset,
};
pub use transfer_ownership::{
    AnswerOwnershipTransfer, CancelOwnershipTransfer, OfferOwnership, OfferOwnershipError,
    OwnershipTransferError, OwnershipTransferSummary, ViewOwnershipTransfer,
    ViewOwnershipTransferError,
};
pub use view_my_account::{MyAccount, ViewMyAccount};
pub use view_server_status::{ServerStatus, ViewServerStatus};
pub use view_team_code::{ViewTeamCode, ViewTeamCodeError};
