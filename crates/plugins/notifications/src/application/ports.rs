//! Output ports of the notifications plugin.

use std::future::Future;

use ceiba_kernel::Timestamp;

use crate::domain::{
    AccountId, Activity, IssueId, IssueNow, Notification, NotificationId, OrganizationId, ProjectId,
};

/// Failure of whatever is behind a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// Everything the plugin asks of Ceiba. `ceiba-integration` answers it with
/// the use cases of the modules: the plugin never touches their storage.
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

    /// Whether the account may work in the organization.
    fn belongs(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// The organizations the account may work in now (E9-3).
    fn organizations_of(
        &self,
        account: AccountId,
    ) -> impl Future<Output = Result<Vec<OrganizationId>, StorageError>> + Send;

    /// The current key of the project, if the account may see it.
    fn project_key(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> impl Future<Output = Result<Option<String>, StorageError>> + Send;

    /// The issue of an activity, with the text the activity wrote; `None`
    /// if it is not seen any more.
    fn issue(
        &self,
        activity: &Activity,
    ) -> impl Future<Output = Result<Option<IssueNow>, StorageError>> + Send;

    /// Makes the account follow the issue, with its own permissions; nothing
    /// if it already does or may not.
    fn follow(
        &self,
        account: AccountId,
        activity: &Activity,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// The account with that username, if there is one.
    fn account_named(
        &self,
        username: &str,
    ) -> impl Future<Output = Result<Option<AccountId>, StorageError>> + Send;

    fn username(
        &self,
        account: AccountId,
    ) -> impl Future<Output = Result<Option<String>, StorageError>> + Send;
}

/// Persistence of the notifications.
pub trait NotificationRepository {
    /// Stores them in one transaction. One of a person and an event already
    /// stored is left as it is, so a repeated delivery tells nothing twice.
    /// Those still unread at `relay_at` are for another channel.
    fn add(
        &self,
        notifications: &[Notification],
        relay_at: Timestamp,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// The latest of a person in an organization, the newest first.
    fn latest(
        &self,
        recipient: AccountId,
        organization: OrganizationId,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Notification>, StorageError>> + Send;

    /// Marks as read those of `ids` that are of `recipient` in
    /// `organization`; the rest are ignored, and one already read keeps its
    /// moment.
    fn mark_read(
        &self,
        recipient: AccountId,
        organization: OrganizationId,
        ids: &[NotificationId],
        at: Timestamp,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Everything unread that waits for another channel, the oldest first,
    /// of one person in one organization with something due at `now`. Nobody
    /// else gets any of it until `until`.
    fn take_due(
        &self,
        now: Timestamp,
        until: Timestamp,
    ) -> impl Future<Output = Result<Vec<Notification>, StorageError>> + Send;

    /// Those of `ids` wait for no other channel any more.
    fn relayed(
        &self,
        ids: &[NotificationId],
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// Removes those of an issue.
    fn forget_issue(&self, issue: IssueId)
    -> impl Future<Output = Result<(), StorageError>> + Send;
}
