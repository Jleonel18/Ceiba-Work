//! Ports of the email plugin: what it needs from the rest of Ceiba, its own
//! storage and the mail server.

use std::fmt;

use ceiba_kernel::Id;

use crate::domain::{AccountId, Message, News, OrganizationId, Preference};

/// The storage failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for StorageError {}

/// What one person did not read in the bell in time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub recipient: AccountId,
    pub organization: OrganizationId,
    /// Everything taken, to settle it once it is told or need not be.
    pub taken: Vec<Id>,
    /// What they may still see of it, the oldest first.
    pub news: Vec<News>,
}

/// What the plugin asks of the modules and of the notifications plugin.
pub trait Core {
    /// Whether the organization uses the plugin.
    fn is_chosen(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Whether the account may work in the organization now.
    fn belongs(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// The email address of the account, if it has one.
    fn address(
        &self,
        account: AccountId,
    ) -> impl Future<Output = Result<Option<String>, StorageError>> + Send;

    /// `None` if there is no such organization.
    fn organization_name(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Option<String>, StorageError>> + Send;

    /// What the next person did not read in time, if anybody. Nobody else
    /// gets it for a while; if it is not settled by then, it comes again.
    fn take_unread(&self) -> impl Future<Output = Result<Option<Unread>, StorageError>> + Send;

    /// What was `taken` does not come again.
    fn settle(&self, taken: &[Id]) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// What each person prefers in each organization.
pub trait PreferenceRepository {
    /// `None` if they never said.
    fn find(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Option<Preference>, StorageError>> + Send;

    fn save(
        &self,
        account: AccountId,
        organization: OrganizationId,
        preference: Preference,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Why an email was not sent. The texts never have an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailError {
    /// The mail server does not want this one, now or later.
    Refused(String),
    /// It did not work this time: nothing says it is about this email.
    Unavailable(String),
}

/// The mail server.
pub trait Mailer {
    fn send(&self, message: &Message) -> impl Future<Output = Result<(), MailError>> + Send;
}
