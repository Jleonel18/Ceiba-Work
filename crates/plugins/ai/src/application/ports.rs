//! Output ports of the AI plugin.

use std::borrow::Cow;
use std::future::Future;

use ceiba_kernel::Id;

use crate::domain::{
    AccountId, AiConnected, AiDisconnected, ApiKey, Comment, Connection, Model, OrganizationId,
    Project, ProjectId, Reply, SealedKey, Turn,
};

/// Failure of whatever is behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What an account may do with the AI of an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It connects it and uses it.
    Configures,
    /// It uses it, in the projects it sees.
    Uses,
    /// It is not of the organization.
    None,
}

/// Why there is no project to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    /// It was just created: its workflow is not prepared yet.
    NotPrepared,
    Storage(StorageError),
}

impl From<StorageError> for ProjectError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Everything the plugin asks of Ceiba. `ceiba-integration` answers it with
/// the use cases of the modules, which check what the person may see: the
/// plugin never touches their storage.
pub trait Core {
    /// Whether the organization chose this plugin.
    fn is_chosen(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Whether the project uses it: its organization chose it and the
    /// project did not turn it off (E11-3).
    fn is_on(
        &self,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Whether the account sees the project.
    fn sees(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    fn standing(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Standing, StorageError>> + Send;

    /// The project with all its issues; `None` if the account does not see
    /// it.
    fn project(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<Option<Project>, ProjectError>> + Send;

    /// Whether the project has that key, or had it before (E2-4).
    fn is_key_of(
        &self,
        organization: OrganizationId,
        project: ProjectId,
        key: &str,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// The comments of an issue, the oldest first; none if it is gone.
    fn comments(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        issue: Id,
    ) -> impl Future<Output = Result<Vec<Comment>, StorageError>> + Send;
}

/// Everything a model is told to answer a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// Who it is and what it must do. Always the same.
    pub instructions: Cow<'static, str>,
    /// The project. The same while nobody changes it, so that the provider
    /// can remember it from one question to the next.
    pub project: String,
    /// What was said, without the last question.
    pub before: Vec<Turn>,
    /// What only matters for this question, such as today's date.
    pub details: String,
    pub question: String,
}

/// Why the provider did not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// It does not accept the key, or the key may not use that model.
    KeyRefused,
    /// The account has no credit left, or reached its spending limit.
    NoCredit,
    RateLimited,
    /// The model declined to answer.
    Declined,
    /// The answer was cut before its end: it was too long.
    AnswerTooLong,
    /// The program that asks is not on this computer (D91).
    NotDownloaded,
    /// It does not accept what is asked, and will not if it is repeated,
    /// such as a model the account may not use. With the detail for the
    /// logs, like the next one.
    Rejected(String),
    /// It did not answer, or not with what it was asked for. With the detail
    /// for the logs, which holds neither the key nor what was said.
    Unavailable(String),
}

/// The providers of artificial intelligence (D13), each with the key of the
/// organization that chose it (E14-8).
pub trait AiProvider {
    /// The name of that model today, for people.
    fn model_name(&self, model: Model) -> &'static str;

    /// Whether that model answers with that key: it asks it the least there
    /// is, which costs next to nothing.
    fn check(
        &self,
        key: &ApiKey,
        model: Model,
    ) -> impl Future<Output = Result<(), ProviderError>> + Send;

    fn answer(
        &self,
        key: &ApiKey,
        model: Model,
        prompt: &Prompt,
    ) -> impl Future<Output = Result<Reply, ProviderError>> + Send;
}

/// Why a key could not be sealed or opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultError {
    /// The installation has no key of its own.
    NoKey,
    /// It was sealed with another one, or for something else.
    Unreadable,
}

/// Seals the keys with the key of the installation, which is never in the
/// database.
pub trait KeyVault {
    fn has_key(&self) -> bool;

    /// What is sealed for a `purpose` only opens for the same one.
    fn seal(&self, key: &ApiKey, purpose: &str) -> Result<SealedKey, VaultError>;

    fn open(&self, sealed: &SealedKey, purpose: &str) -> Result<ApiKey, VaultError>;
}

/// Persistence of the connections.
pub trait ConnectionStore {
    fn find(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Option<Connection>, StorageError>> + Send;

    /// Stores the connection, in the place of the one there was, and the
    /// event, in one transaction. If it `keeps_key`, only while that key is
    /// still the one stored, of that provider: `false`, and nothing stored,
    /// if meanwhile it was deleted or replaced.
    fn connect(
        &self,
        event: &AiConnected,
        keeps_key: bool,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Deletes the connection and stores the event, in one transaction.
    /// `false`, and nothing stored, if there was none.
    fn disconnect(
        &self,
        event: &AiDisconnected,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}
