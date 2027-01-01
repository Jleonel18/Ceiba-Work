//! The bell with the notifications of the person (E9-2, D72).

use crate::app::Ticket;
use crate::gateway::{Notification, OrganizationId};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bell {
    /// `None` until they are read, and without the plugin: there is no bell.
    pub(crate) notifications: Option<Vec<Notification>>,
    pub(crate) loading: Option<Ticket>,
    /// The wait before asking again on its own.
    pub(crate) waiting: Option<Ticket>,
    /// Being marked as read: what is read meanwhile may still say unread.
    pub(crate) marking: Option<Ticket>,
}

impl Bell {
    /// The latest notifications, newest first.
    pub fn notifications(&self) -> Option<&[Notification]> {
        self.notifications.as_deref()
    }

    pub fn unread(&self) -> usize {
        let shown = self.notifications().unwrap_or_default();
        shown.iter().filter(|shown| !shown.read).count()
    }
}

/// How many the person has unread in each of their organizations that uses
/// the plugin (E9-3, D110), as the server last counted them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnreadPerOrganization {
    pub(crate) counts: Vec<(OrganizationId, usize)>,
    pub(crate) loading: Option<Ticket>,
    /// The wait before asking again on its own.
    pub(crate) waiting: Option<Ticket>,
}

impl UnreadPerOrganization {
    pub(crate) fn of(&self, organization: &OrganizationId) -> usize {
        let mut counts = self.counts.iter();
        let found = counts.find(|(id, _)| id == organization);
        found.map_or(0, |(_, unread)| *unread)
    }

    /// What the bell of `organization` says, which is newer.
    pub(crate) fn note(&mut self, organization: &OrganizationId, unread: usize) {
        for (id, count) in &mut self.counts {
            if id == organization {
                *count = unread;
            }
        }
    }
}
