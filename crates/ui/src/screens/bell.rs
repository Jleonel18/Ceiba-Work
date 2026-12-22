//! The bell with the notifications of the person (E9-2, D72).

use crate::app::Ticket;
use crate::gateway::Notification;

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
