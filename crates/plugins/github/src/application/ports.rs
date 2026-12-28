//! Output ports of the GitHub plugin.

use std::future::Future;

use ceiba_kernel::Timestamp;

use crate::domain::{
    AccessToken, AccountId, Activity, IssueId, Link, LinkKey, OrganizationId, Problem, ProjectId,
    Repository, RepositoryConnected, RepositoryDisconnected, RepositoryId, RepositoryName,
    SealedToken,
};

/// Failure of whatever is behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// Whether an account may do something in a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Allowed,
    NotAllowed,
    /// No such project, or the account is not of it: the same answer.
    NotFound,
}

/// Everything the plugin asks of Ceiba. `ceiba-integration` answers it with
/// the use cases of the modules: the plugin never touches their storage.
pub trait Core {
    /// Whether the project uses this plugin: its organization chose it and
    /// the project did not turn it off (E11-3).
    fn is_on(
        &self,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Whether the account may manage the integrations of the project.
    fn may_connect(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<Permission, StorageError>> + Send;

    /// The number of an issue, if the account may see it.
    fn issue_number(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
    ) -> impl Future<Output = Result<Option<u32>, StorageError>> + Send;

    fn project_exists(
        &self,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Whether the key is the one of the project, or was before.
    fn is_key_of(
        &self,
        organization: OrganizationId,
        project: ProjectId,
        key: &str,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// Why GitHub did not answer what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubError {
    TokenRefused,
    RepositoryNotFound,
    RateLimited,
    /// The program that asks is not on this computer (D91).
    NotDownloaded,
    /// With the detail for the logs, which never holds the token.
    Unreachable(String),
}

impl GitHubError {
    pub fn problem(&self) -> Problem {
        match self {
            Self::TokenRefused => Problem::TokenRefused,
            Self::RepositoryNotFound => Problem::RepositoryNotFound,
            Self::RateLimited => Problem::RateLimited,
            Self::NotDownloaded | Self::Unreachable(_) => Problem::Unreachable,
        }
    }
}

/// From when something is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Since {
    /// The commits, by when they were made.
    pub commits: Timestamp,
    /// The pull requests that are not open, by when they changed.
    pub pulls: Timestamp,
}

/// What the plugin asks of GitHub. It only reads.
pub trait GitHub {
    /// The name of the repository as GitHub writes it, if the token opens
    /// it.
    fn find(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
    ) -> impl Future<Output = Result<RepositoryName, GitHubError>> + Send;

    fn activity(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
        since: Since,
    ) -> impl Future<Output = Result<Activity, GitHubError>> + Send;
}

/// Why a token could not be sealed or opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultError {
    /// The installation has no key.
    NoKey,
    /// It was sealed with another key, or for something else.
    Unreadable,
}

/// Seals the tokens with the key of the installation, which is never in the
/// database.
pub trait TokenVault {
    fn has_key(&self) -> bool;

    /// What is sealed for a `purpose` only opens for the same one.
    fn seal(&self, token: &AccessToken, purpose: &str) -> Result<SealedToken, VaultError>;

    fn open(&self, sealed: &SealedToken, purpose: &str) -> Result<AccessToken, VaultError>;
}

/// What a question to GitHub changes in what is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncResult {
    /// The new [`Repository::synced_at`]; `None` leaves the one it had.
    pub synced_at: Option<Timestamp>,
    pub problem: Option<Problem>,
    pub next_sync_at: Timestamp,
    pub gone: Vec<LinkKey>,
    pub changed: Vec<Link>,
}

/// Persistence of the repositories and of what names the issues.
pub trait RepositoryStore {
    /// Stores the repository and the event in one transaction, to be asked
    /// for at once. One already connected to the project with that name
    /// keeps its identifier, its links and when it was last asked for; the
    /// rest is replaced, without its problem. Returns it as it is stored.
    fn connect(
        &self,
        event: &RepositoryConnected,
    ) -> impl Future<Output = Result<Repository, StorageError>> + Send;

    /// Removes the repository with its links, and stores the event, in one
    /// transaction. `false`, and nothing stored, if it was not there.
    fn disconnect(
        &self,
        event: &RepositoryDisconnected,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Removes the repository with its links, if it is there. For one whose
    /// project does not exist any more: nobody did it, so it has no event.
    fn forget(&self, id: RepositoryId) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Those of a project, by name.
    fn of_project(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<Repository>, StorageError>> + Send;

    /// Takes one whose time to be asked for has come, and leaves its next
    /// time at `until`: whoever else asks before then does not get it.
    fn take_due(
        &self,
        now: Timestamp,
        until: Timestamp,
    ) -> impl Future<Output = Result<Option<Repository>, StorageError>> + Send;

    /// Takes that one, whether or not its time has come.
    fn take(
        &self,
        id: RepositoryId,
        until: Timestamp,
    ) -> impl Future<Output = Result<Option<Repository>, StorageError>> + Send;

    fn links(
        &self,
        id: RepositoryId,
    ) -> impl Future<Output = Result<Vec<Link>, StorageError>> + Send;

    /// Stores the result in one transaction. `false`, and nothing stored, if
    /// `repository` is not there any more or has another token by now: the
    /// answer is of another time.
    fn finish_sync(
        &self,
        repository: &Repository,
        result: &SyncResult,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// What names an issue, in every repository of its project, in no
    /// particular order.
    fn links_of_issue(
        &self,
        project: ProjectId,
        issue_number: u32,
    ) -> impl Future<Output = Result<Vec<(RepositoryName, Link)>, StorageError>> + Send;
}
