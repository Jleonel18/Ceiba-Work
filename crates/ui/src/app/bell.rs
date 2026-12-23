//! The bell with the notifications of the person (E9-2, D72).

use super::{App, Command, Msg, Route, Ticket};
use crate::gateway::{GatewayError, Notification};
use crate::screens::bell::Bell;

/// How often the bell asks again on its own.
const EVERY_MS: u32 = 60_000;

impl App {
    /// The bell of the person signed in; its plugin may be off.
    pub fn bell(&self) -> &Bell {
        &self.bell
    }

    /// Notifications are for teams: the desktop does not ask (D72).
    pub(super) fn load_bell(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        if self.is_local() || self.bell.marking.is_some() {
            return Vec::new();
        }
        let ticket = self.ticket();
        self.bell.loading = Some(ticket);
        self.bell.waiting = None;
        vec![Command::LoadBell(ticket, organization)]
    }

    pub(super) fn bell_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Option<Vec<Notification>>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.bell.loading != Some(ticket) {
            return Vec::new();
        }
        self.bell.loading = None;
        match answer {
            // Without the plugin there is nothing to ask for again.
            Ok(None) => {
                self.bell.notifications = None;
                return Vec::new();
            }
            Ok(notifications) => self.bell.notifications = notifications,
            // What is shown stays; the next time may answer.
            Err(_) => {}
        }
        let wait = self.ticket();
        self.bell.waiting = Some(wait);
        vec![Command::Wait(wait, EVERY_MS)]
    }

    pub(super) fn mark_all_read(&mut self) -> Vec<Command> {
        let shown = self.bell.notifications().unwrap_or_default().iter();
        let unread = shown.filter(|shown| !shown.read);
        let ids = unread.map(|unread| unread.id.clone()).collect();
        self.mark_read(ids)
    }

    /// They are shown as read at once; the bell is read again after the
    /// answer, which puts back what could not be marked.
    fn mark_read(&mut self, ids: Vec<String>) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        if ids.is_empty() {
            return Vec::new();
        }
        for shown in self.bell.notifications.iter_mut().flatten() {
            shown.read |= ids.contains(&shown.id);
        }
        let ticket = self.ticket();
        self.bell.marking = Some(ticket);
        self.bell.loading = None;
        self.bell.waiting = None;
        vec![Command::MarkNotificationsRead(ticket, organization, ids)]
    }

    pub(super) fn notifications_read(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.bell.marking != Some(ticket) {
            return Vec::new();
        }
        self.bell.marking = None;
        self.load_bell()
    }

    /// Goes to the board of the issue and opens its panel there.
    pub(super) fn notification_pressed(&mut self, id: &str) -> Vec<Command> {
        let mut shown = self.bell.notifications().unwrap_or_default().iter();
        let Some(pressed) = shown.find(|shown| shown.id == id).cloned() else {
            return Vec::new();
        };
        let mut commands = Vec::new();
        if !pressed.read {
            commands.extend(self.mark_read(vec![pressed.id]));
        }
        commands.extend(self.update(Msg::Navigate(Route::Project(pressed.project))));
        self.issue_to_open = Some(pressed.issue);
        // On a board already open, the issue may be there or be newer than
        // the last read; otherwise the board is on its way.
        if self.project_page_mut().is_some() {
            match self.open_told_issue() {
                Some(opened) => commands.extend(opened),
                None => commands.extend(self.load_issues()),
            }
        }
        commands
    }

    /// Opens the issue of the notification pressed, if its board has it.
    pub(super) fn open_told_issue(&mut self) -> Option<Vec<Command>> {
        let issue = self.issue_to_open.clone()?;
        self.project_page_mut()?.board.issue(&issue)?;
        self.issue_to_open = None;
        Some(self.open_issue_panel(issue))
    }
}
