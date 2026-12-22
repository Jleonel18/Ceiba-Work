use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ceiba_kernel::Timestamp;

use crate::application::ports::{NotificationRepository, StorageError};
use crate::domain::{AccountId, IssueId, Notification, NotificationId, OrganizationId};

/// Notifications kept in memory for tests. Clones share their storage.
#[derive(Debug, Clone, Default)]
pub struct InMemoryNotificationRepository {
    stored: Arc<Mutex<Vec<Notification>>>,
    /// When each one that waits for another channel is due.
    waiting: Arc<Mutex<BTreeMap<NotificationId, Timestamp>>>,
}

impl InMemoryNotificationRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn stored(&self) -> MutexGuard<'_, Vec<Notification>> {
        self.stored.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn waiting(&self) -> MutexGuard<'_, BTreeMap<NotificationId, Timestamp>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl NotificationRepository for InMemoryNotificationRepository {
    async fn add(
        &self,
        notifications: &[Notification],
        relay_at: Timestamp,
    ) -> Result<(), StorageError> {
        let mut stored = self.stored();
        for new in notifications {
            let told = |known: &Notification| {
                known.recipient_id == new.recipient_id && known.event_id == new.event_id
            };
            if !stored.iter().any(told) {
                stored.push(new.clone());
                self.waiting().insert(new.id, relay_at);
            }
        }
        Ok(())
    }

    async fn latest(
        &self,
        recipient: AccountId,
        organization: OrganizationId,
        limit: usize,
    ) -> Result<Vec<Notification>, StorageError> {
        let mut latest: Vec<_> = self
            .stored()
            .iter()
            .filter(|known| {
                known.recipient_id == recipient && known.organization_id == organization
            })
            .cloned()
            .collect();
        latest.sort_by_key(|known| std::cmp::Reverse((known.occurred_at, known.id)));
        latest.truncate(limit);
        Ok(latest)
    }

    async fn mark_read(
        &self,
        recipient: AccountId,
        organization: OrganizationId,
        ids: &[NotificationId],
        at: Timestamp,
    ) -> Result<(), StorageError> {
        for known in self.stored().iter_mut() {
            if known.recipient_id == recipient
                && known.organization_id == organization
                && ids.contains(&known.id)
            {
                known.read_at.get_or_insert(at);
            }
        }
        Ok(())
    }

    async fn take_due(
        &self,
        now: Timestamp,
        until: Timestamp,
    ) -> Result<Vec<Notification>, StorageError> {
        let stored = self.stored();
        let mut waiting = self.waiting();
        let mut unread: Vec<_> = stored
            .iter()
            .filter(|known| known.read_at.is_none() && waiting.contains_key(&known.id))
            .collect();
        let Some(first) = unread
            .iter()
            .filter(|known| waiting[&known.id] <= now)
            .min_by_key(|known| waiting[&known.id])
            .map(|known| (known.recipient_id, known.organization_id))
        else {
            return Ok(Vec::new());
        };
        unread.retain(|known| (known.recipient_id, known.organization_id) == first);
        unread.sort_by_key(|known| (known.occurred_at, known.id));
        for known in &unread {
            waiting.insert(known.id, until);
        }
        Ok(unread.into_iter().cloned().collect())
    }

    async fn relayed(&self, ids: &[NotificationId]) -> Result<(), StorageError> {
        self.waiting().retain(|id, _| !ids.contains(id));
        Ok(())
    }

    async fn forget_issue(&self, issue: IssueId) -> Result<(), StorageError> {
        self.stored().retain(|known| known.issue_id != issue);
        Ok(())
    }
}
