//! Output ports of the MCP plugin.

use std::future::Future;

use ceiba_kernel::Id;

use crate::domain::{Caller, Comment, Issue, NewIssue, Project, ProjectSummary, Status};

/// Failure of whatever is behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// Why Ceiba did not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// It does not exist, is not allowed or breaks a rule. The reason is
    /// written for the assistant, so that it can correct itself.
    Refused(String),
    Storage(StorageError),
}

impl From<StorageError> for CoreError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Everything the plugin asks of Ceiba. `ceiba-integration` answers it with
/// the use cases of the modules, which check on each call what the person
/// may do: the plugin never touches their storage.
pub trait Core {
    /// Whether the organization chose this plugin.
    fn is_chosen(
        &self,
        organization: Id,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Whether the project uses it: its organization chose it and the
    /// project did not turn it off (E11-3).
    fn is_on(
        &self,
        organization: Id,
        project: Id,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// The projects of the person.
    fn projects(
        &self,
        caller: &Caller,
    ) -> impl Future<Output = Result<Vec<ProjectSummary>, CoreError>> + Send;

    fn project(
        &self,
        caller: &Caller,
        key: &str,
    ) -> impl Future<Output = Result<Project, CoreError>> + Send;

    /// Every issue of the project.
    fn issues(
        &self,
        caller: &Caller,
        project: &Project,
    ) -> impl Future<Output = Result<Vec<Issue>, CoreError>> + Send;

    /// The comments of an issue, the oldest first.
    fn comments(
        &self,
        caller: &Caller,
        project: &Project,
        issue: &Issue,
    ) -> impl Future<Output = Result<Vec<Comment>, CoreError>> + Send;

    /// The username of someone an issue names, also if they left the project.
    fn username(
        &self,
        account: Id,
    ) -> impl Future<Output = Result<Option<String>, CoreError>> + Send;

    fn create(
        &self,
        caller: &Caller,
        project: &Project,
        new: NewIssue,
    ) -> impl Future<Output = Result<Issue, CoreError>> + Send;

    /// Saves the fields of `issue`, unless it changed since it was read. Its
    /// type and its status are not saved.
    fn edit(
        &self,
        caller: &Caller,
        project: &Project,
        issue: Issue,
    ) -> impl Future<Output = Result<Issue, CoreError>> + Send;

    fn move_to(
        &self,
        caller: &Caller,
        project: &Project,
        issue: &Issue,
        status: &Status,
    ) -> impl Future<Output = Result<Issue, CoreError>> + Send;

    fn comment(
        &self,
        caller: &Caller,
        project: &Project,
        issue: &Issue,
        text: String,
    ) -> impl Future<Output = Result<(), CoreError>> + Send;
}
