use std::collections::HashMap;

use ceiba_kernel::Clock;

use super::ports::{Core, NotificationRepository, StorageError};
use crate::domain::{AccountId, Notification, NotificationId, OrganizationId};

/// How many notifications the bell shows: the latest.
pub const BELL_SIZE: usize = 50;

/// Why the bell was not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BellError {
    /// The actor may not work in the organization.
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for BellError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// A notification with the key its issue has now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BellItem {
    pub notification: Notification,
    pub issue_key: String,
}

/// What the bell shows, the newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bell {
    /// The organization does not use the plugin: there is no bell.
    Off,
    On(Vec<BellItem>),
}

/// Those a bell tells of, before looking at what the person may see now.
pub(super) async fn latest<R: NotificationRepository>(
    notifications: &R,
    account: AccountId,
    organization: OrganizationId,
) -> Result<Vec<Notification>, StorageError> {
    notifications.latest(account, organization, BELL_SIZE).await
}

/// Those of the projects `account` may see now, with the key of each issue.
pub(super) async fn with_keys<C: Core>(
    core: &C,
    account: AccountId,
    organization: OrganizationId,
    notifications: Vec<Notification>,
) -> Result<Vec<BellItem>, StorageError> {
    let mut keys = HashMap::new();
    let mut items = Vec::with_capacity(notifications.len());
    for notification in notifications {
        let project = notification.project_id;
        let key = match keys.get(&project) {
            Some(key) => key,
            None => {
                let key = core.project_key(account, organization, project).await?;
                keys.entry(project).or_insert(key)
            }
        };
        if let Some(key) = key {
            items.push(BellItem {
                issue_key: format!("{key}-{}", notification.issue_number),
                notification,
            });
        }
    }
    Ok(items)
}

/// Use case: each person sees their own notifications (E9-2), those of the
/// projects they may see now.
pub struct ViewBell<'a, R, C> {
    notifications: &'a R,
    core: &'a C,
}

impl<'a, R: NotificationRepository, C: Core> ViewBell<'a, R, C> {
    pub fn new(notifications: &'a R, core: &'a C) -> Self {
        Self {
            notifications,
            core,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<Bell, BellError> {
        if !self.core.belongs(actor, organization).await? {
            return Err(BellError::NotAllowed);
        }
        if !self.core.is_chosen(organization).await? {
            return Ok(Bell::Off);
        }
        let latest = latest(self.notifications, actor, organization).await?;
        let items = with_keys(self.core, actor, organization, latest).await?;
        Ok(Bell::On(items))
    }
}

/// Use case: each person marks their own notifications as read (E9-2). Those
/// of others are ignored, without telling that they exist.
pub struct MarkNotificationsRead<'a, R, C, K> {
    notifications: &'a R,
    core: &'a C,
    clock: &'a K,
}

impl<'a, R: NotificationRepository, C: Core, K: Clock> MarkNotificationsRead<'a, R, C, K> {
    pub fn new(notifications: &'a R, core: &'a C, clock: &'a K) -> Self {
        Self {
            notifications,
            core,
            clock,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        ids: &[NotificationId],
    ) -> Result<(), BellError> {
        if !self.core.belongs(actor, organization).await? {
            return Err(BellError::NotAllowed);
        }
        self.notifications
            .mark_read(actor, organization, ids, self.clock.now())
            .await?;
        Ok(())
    }
}
