//! Application layer of the identity module: one use case per user story
//! action (input ports) plus the output ports they need.
//!
//! Authorization happens here: every use case receives the actor and checks
//! its role before touching the domain.

mod authenticate;
mod change_password;
mod list_accounts;
mod list_sessions;
mod log_in;
mod log_out;
pub mod ports;
mod register_account;
mod reset_password;
mod view_team_code;

pub use authenticate::{Authenticate, AuthenticateError, Authenticated};
pub use change_password::{
    ChangePassword, ChangePasswordCommand, ChangePasswordError, PasswordChanged,
};
pub use list_accounts::{AccountSummary, ListAccounts, ListAccountsError};
pub use list_sessions::{ListSessions, SessionSummary};
pub use log_in::{LogIn, LogInCommand, LogInError, LoggedIn};
pub use log_out::{LogOut, LogOutError};

pub use register_account::{RegisterAccount, RegisterAccountCommand, RegisterAccountError};
pub use reset_password::{
    CompletePasswordReset, CompletePasswordResetCommand, CompletePasswordResetError,
    IssuePasswordReset, IssuePasswordResetError, IssuedPasswordReset,
};
pub use view_team_code::{ViewTeamCode, ViewTeamCodeError};
