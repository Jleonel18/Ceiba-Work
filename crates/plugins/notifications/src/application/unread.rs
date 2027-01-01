use super::bell::{latest, with_keys};
use super::ports::{Core, NotificationRepository, StorageError};
use crate::domain::{AccountId, OrganizationId};

/// How many notifications a person has unread in an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadIn {
    pub organization: OrganizationId,
    pub unread: usize,
}

/// Use case: each person knows how many unread notifications they have in
/// each of their organizations (E9-3, D110), the number of its bell. One
/// that does not use the plugin is not listed.
///
/// No role is checked: an account only ever asks for its own.
pub struct CountUnread<'a, R, C> {
    notifications: &'a R,
    core: &'a C,
}

impl<'a, R: NotificationRepository, C: Core> CountUnread<'a, R, C> {
    pub fn new(notifications: &'a R, core: &'a C) -> Self {
        Self {
            notifications,
            core,
        }
    }

    pub async fn execute(&self, actor: AccountId) -> Result<Vec<UnreadIn>, StorageError> {
        let mut counts = Vec::new();
        for organization in self.core.organizations_of(actor).await? {
            if !self.core.is_chosen(organization).await? {
                continue;
            }
            let mut told = latest(self.notifications, actor, organization).await?;
            // Only the projects of what is unread have to be asked about.
            told.retain(|notification| notification.read_at.is_none());
            let unread = with_keys(self.core, actor, organization, told).await?.len();
            counts.push(UnreadIn {
                organization,
                unread,
            });
        }
        Ok(counts)
    }
}
