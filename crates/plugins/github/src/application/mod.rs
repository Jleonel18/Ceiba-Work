//! Application layer of the GitHub plugin.

mod connect;
pub mod ports;
mod sync;
mod view;

pub use connect::{ConnectError, ConnectRepository, DisconnectError, DisconnectRepository};
pub use sync::{SyncDue, SyncError, SyncNow, SyncReport};
pub use view::{
    IssueGitHub, IssueGitHubError, LinkedItem, ListError, ListRepositories, ProjectRepositories,
    ViewIssueGitHub,
};
