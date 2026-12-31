//! Founding one's own organization (E18-1, D107).

use super::{App, Command, Route, Screen, Ticket};
use crate::gateway::{EnteredOrganization, GatewayError, MyOrganization, OrganizationRole};
use crate::screens::create::NameError;
use crate::screens::found_organization::{FoundOrganizationDialog, FoundOrganizationNotice};

impl App {
    /// The window to found an organization, over whatever screen.
    pub fn found_organization(&self) -> Option<&FoundOrganizationDialog> {
        self.founding.as_ref()
    }

    /// Whether the interface offers it: where the server lets people found
    /// one, to someone signed in.
    pub fn offers_founding(&self) -> bool {
        let someone =
            self.session.is_some() || matches!(self.screen, Screen::NotInOrganization { .. });
        self.may_found && someone
    }

    /// The organization the person has just founded.
    pub fn just_founded(&self) -> Option<&str> {
        self.just_founded.as_deref()
    }

    pub(super) fn open_founding(&mut self) -> Vec<Command> {
        if self.offers_founding() && self.founding.is_none() {
            self.founding = Some(FoundOrganizationDialog::default());
        }
        Vec::new()
    }

    pub(super) fn founding_name_typed(&mut self, name: String) -> Vec<Command> {
        if let Some(dialog) = &mut self.founding
            && !dialog.is_sending()
        {
            if !name.trim().is_empty() {
                dialog.name_error = None;
            }
            dialog.name = name;
        }
        Vec::new()
    }

    /// Unless it is on its way: its answer belongs there.
    pub(super) fn close_founding(&mut self) -> Vec<Command> {
        if self.founding.as_ref().is_some_and(|it| !it.is_sending()) {
            self.founding = None;
        }
        Vec::new()
    }

    pub(super) fn submit_founding(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(dialog) = &mut self.founding else {
            return Vec::new();
        };
        if dialog.is_sending() {
            return Vec::new();
        }
        let name = dialog.name.trim().to_owned();
        if name.is_empty() {
            dialog.name_error = Some(NameError::Missing);
            return Vec::new();
        }
        dialog.pending = Some(ticket);
        dialog.name_error = None;
        dialog.notice = None;
        vec![Command::FoundAnother(ticket, name)]
    }

    /// Founded: it opens, on «Mis proyectos».
    pub(super) fn founded_another(
        &mut self,
        ticket: Ticket,
        answer: Result<EnteredOrganization, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        // The window goes with the session: without it, whoever asked is
        // not the one here now.
        let Some(dialog) = &mut self.founding else {
            return Vec::new();
        };
        if dialog.pending != Some(ticket) {
            return Vec::new();
        }
        let error = match answer {
            Ok(founded) => {
                self.route = Route::Projects;
                let Some(mut session) = self.session.take() else {
                    // Expelled from the only one: who they are is asked,
                    // and the window waits for it.
                    dialog.founded = Some(founded.name);
                    return vec![self.load_me(false)];
                };
                session.move_to(MyOrganization {
                    id: founded.id,
                    name: founded.name.clone(),
                    role: OrganizationRole::Owner,
                    expelled: false,
                });
                let commands = self.open_session(session);
                self.just_founded = Some(founded.name);
                return commands;
            }
            Err(error) => error,
        };
        dialog.pending = None;
        match error.code() {
            Some("organization_name_missing") => dialog.name_error = Some(NameError::Missing),
            Some("organization_name_too_long") => dialog.name_error = Some(NameError::TooLong),
            Some("organization_limit_reached") => {
                dialog.notice = Some(FoundOrganizationNotice::LimitReached);
            }
            // The screen of the expelled has no session for `ended`.
            Some("invalid_session") if self.session.is_none() => self.sign_in_again(),
            _ if error.outcome_unknown() => {
                dialog.notice = Some(FoundOrganizationNotice::OutcomeUnknown);
            }
            _ => dialog.notice = Some(FoundOrganizationNotice::Failed(error.failure())),
        }
        Vec::new()
    }
}
