use std::collections::BTreeSet;

use ceiba_kernel::IdGenerator;

use super::ports::{Core, NotificationRepository, StorageError};
use crate::domain::{Activity, Notification, NotificationId, What, mentions};

/// Use case: with each thing that happens to an issue, tells whoever must
/// know (E9-1, D72), if the organization chose the plugin.
///
/// It has no actor of its own: it reacts to an event already allowed. Only
/// people who may see the project are told. Repeating it changes nothing.
pub struct NotifyActivity<'a, R, C, G> {
    notifications: &'a R,
    core: &'a C,
    ids: &'a G,
}

impl<'a, R, C, G> NotifyActivity<'a, R, C, G>
where
    R: NotificationRepository,
    C: Core,
    G: IdGenerator,
{
    pub fn new(notifications: &'a R, core: &'a C, ids: &'a G) -> Self {
        Self {
            notifications,
            core,
            ids,
        }
    }

    pub async fn execute(&self, activity: &Activity) -> Result<(), StorageError> {
        // Also without the plugin: it may have been in use before.
        if activity.what == What::Deleted {
            return self.notifications.forget_issue(activity.issue_id).await;
        }
        let organization = activity.organization_id;
        if !self.core.is_chosen(organization).await? {
            return Ok(());
        }
        let Some(issue) = self.core.issue(activity).await? else {
            return Ok(());
        };
        if let Some(follower) = activity.new_follower(&issue) {
            self.core.follow(follower, activity).await?;
        }
        let mut mentioned = BTreeSet::new();
        for name in issue.text.as_deref().map(mentions).unwrap_or_default() {
            mentioned.extend(self.core.account_named(&name).await?);
        }
        let mut told = Vec::new();
        for (recipient, reason) in activity.audience(&issue, &mentioned) {
            let sees = self
                .core
                .project_key(recipient, organization, activity.project_id)
                .await?
                .is_some();
            if sees {
                told.push((recipient, reason));
            }
        }
        if told.is_empty() {
            return Ok(());
        }
        let actor_name = self
            .core
            .username(activity.actor_id)
            .await?
            .unwrap_or_default();
        let notifications: Vec<Notification> = told
            .into_iter()
            .map(|(recipient_id, reason)| Notification {
                id: NotificationId::new(self.ids.generate()),
                recipient_id,
                event_id: activity.event_id,
                organization_id: organization,
                project_id: activity.project_id,
                issue_id: activity.issue_id,
                issue_number: issue.number,
                issue_title: issue.title.clone(),
                actor_name: actor_name.clone(),
                reason,
                occurred_at: activity.occurred_at,
                read_at: None,
            })
            .collect();
        self.notifications.add(&notifications).await
    }
}
