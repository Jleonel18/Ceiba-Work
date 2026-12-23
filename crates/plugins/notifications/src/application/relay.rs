use std::time::Duration;

use ceiba_kernel::Clock;

use super::bell::{BellItem, with_keys};
use super::ports::{Core, NotificationRepository, StorageError};
use crate::domain::{AccountId, NotificationId, OrganizationId};

/// How long whoever takes what is due has to tell it. If it cannot, it is
/// taken again then.
pub const RELAY_LEASE: Duration = Duration::from_secs(10 * 60);

/// What one person did not read in the bell in time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relay {
    pub recipient: AccountId,
    pub organization: OrganizationId,
    /// Everything taken, to say so when it is done
    /// ([`NotificationRepository::relayed`]).
    pub taken: Vec<NotificationId>,
    /// What they may still see of it, the oldest first.
    pub items: Vec<BellItem>,
}

/// Use case: another channel takes what somebody did not read in the bell
/// (D75), one person at a time. It has no actor: each person is only given
/// what they would see themselves.
pub struct TakeForRelay<'a, R, C, K> {
    notifications: &'a R,
    core: &'a C,
    clock: &'a K,
}

impl<'a, R: NotificationRepository, C: Core, K: Clock> TakeForRelay<'a, R, C, K> {
    pub fn new(notifications: &'a R, core: &'a C, clock: &'a K) -> Self {
        Self {
            notifications,
            core,
            clock,
        }
    }

    pub async fn execute(&self) -> Result<Option<Relay>, StorageError> {
        let now = self.clock.now();
        let until = now.saturating_add(RELAY_LEASE);
        let due = self.notifications.take_due(now, until).await?;
        let Some(first) = due.first() else {
            return Ok(None);
        };
        let (recipient, organization) = (first.recipient_id, first.organization_id);
        let taken = due.iter().map(|one| one.id).collect();
        let sees = self.core.is_chosen(organization).await?
            && self.core.belongs(recipient, organization).await?;
        let items = if sees {
            with_keys(self.core, recipient, organization, due).await?
        } else {
            Vec::new()
        };
        Ok(Some(Relay {
            recipient,
            organization,
            taken,
            items,
        }))
    }
}
