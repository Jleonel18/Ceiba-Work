//! «Mi cuenta»: the sessions of each device and the change of password
//! (E1-3, E1-4; D36).

use super::{App, Command, Screen, Ticket};
use crate::gateway::{GatewayError, OrganizationRole, SessionId, SessionInfo};
use crate::screens::account::{
    AccountPage, Deactivation, DeactivationProblem, Loadable, PasswordField, PasswordNotice,
    SessionNotice,
};
use crate::screens::login::LoginNotice;

impl App {
    pub(super) fn account_page_mut(&mut self) -> Option<&mut AccountPage> {
        match &mut self.screen {
            Screen::Account(page) => Some(page),
            _ => None,
        }
    }

    /// Loads the sessions again, replacing any load on its way.
    pub(super) fn reload_sessions(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(page) = self.account_page_mut() else {
            return Vec::new();
        };
        page.loading = Some(ticket);
        vec![Command::LoadSessions(ticket)]
    }

    pub(super) fn sessions_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<SessionInfo>, GatewayError>,
    ) -> Vec<Command> {
        if !matches!(&self.screen, Screen::Account(page) if page.loading == Some(ticket)) {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(page) = self.account_page_mut() {
            page.loading = None;
            page.sessions = match answer {
                Ok(sessions) => Loadable::Loaded(sessions),
                Err(_) => Loadable::Failed,
            };
        }
        Vec::new()
    }

    pub(super) fn close_session(&mut self, session: SessionId) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(page) = self.account_page_mut() else {
            return Vec::new();
        };
        if page.closing.is_some() {
            return Vec::new();
        }
        page.closing = Some((ticket, session.clone()));
        page.session_notice = None;
        vec![Command::CloseSession(ticket, session)]
    }

    pub(super) fn session_closed(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.account_page_mut() else {
            return Vec::new();
        };
        let Some((_, session)) = page
            .closing
            .clone()
            .filter(|(pending, _)| *pending == ticket)
        else {
            return self.left_meanwhile(ticket, answer.is_ok());
        };
        page.closing = None;
        match answer {
            Ok(()) => {
                let device = page
                    .sessions
                    .loaded()
                    .and_then(|sessions| sessions.iter().find(|one| one.id == session))
                    .and_then(|one| one.device.clone());
                page.session_notice = Some(SessionNotice::Closed(device));
                self.reload_sessions()
            }
            Err(error) => {
                page.session_notice = Some(SessionNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }

    pub(super) fn password_typed(&mut self, field: PasswordField, value: String) -> Vec<Command> {
        if let Some(page) = self.account_page_mut()
            && !page.is_sending()
        {
            match field {
                PasswordField::Current => page.current = value,
                PasswordField::New => page.new = value,
            }
            if page.missing == Some(field) {
                page.missing = None;
            }
            if page
                .error
                .as_ref()
                .is_some_and(|(about, _)| *about == field)
            {
                page.error = None;
            }
            page.password_notice = None;
        }
        Vec::new()
    }

    pub(super) fn change_password(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(page) = self.account_page_mut() else {
            return Vec::new();
        };
        if page.is_sending() {
            return Vec::new();
        }
        page.missing = if page.current.is_empty() {
            Some(PasswordField::Current)
        } else if page.new.is_empty() {
            Some(PasswordField::New)
        } else {
            None
        };
        if page.missing.is_some() {
            return Vec::new();
        }
        page.pending = Some(ticket);
        page.error = None;
        page.password_notice = None;
        vec![Command::ChangePassword {
            ticket,
            current: page.current.clone(),
            new: page.new.clone(),
        }]
    }

    /// The answer to a request sent from an earlier visit to «Mi cuenta»:
    /// the list on screen may have been loaded before it took effect, so
    /// a success loads it again. An answer from another session changes
    /// nothing.
    fn left_meanwhile(&mut self, ticket: Ticket, succeeded: bool) -> Vec<Command> {
        if succeeded && ticket.0 > self.session_began {
            self.reload_sessions()
        } else {
            Vec::new()
        }
    }

    /// A new password stops the personal tokens: the list shows it, and the
    /// one just created is no longer any use.
    fn reload_dead_tokens(&mut self) -> Vec<Command> {
        if let Some(page) = self.account_page_mut() {
            page.assistant.created = None;
        }
        self.reload_access_tokens()
    }

    pub(super) fn password_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.account_page_mut() else {
            return Vec::new();
        };
        if page.pending != Some(ticket) {
            let mut commands = self.left_meanwhile(ticket, answer.is_ok());
            if !commands.is_empty() {
                commands.extend(self.reload_dead_tokens());
            }
            return commands;
        }
        page.pending = None;
        match answer {
            Ok(()) => {
                page.current.clear();
                page.new.clear();
                page.password_notice = Some(PasswordNotice::Changed);
                // The other sessions were closed: the list shows it.
                let mut commands = self.reload_sessions();
                commands.extend(self.reload_dead_tokens());
                commands
            }
            Err(error) => {
                let code = error.code().unwrap_or_default().to_owned();
                if code == "wrong_current_password" {
                    page.error = Some((PasswordField::Current, code));
                } else if code.starts_with("password_") || code == "same_as_current_password" {
                    page.error = Some((PasswordField::New, code));
                } else if code == "too_many_attempts" {
                    page.password_notice = Some(PasswordNotice::TooManyAttempts);
                } else {
                    page.password_notice = Some(PasswordNotice::Failed(error.failure()));
                }
                Vec::new()
            }
        }
    }

    /// The organization whose ownership the person has to transfer before
    /// deactivating their account (E1-10), if they own one.
    pub fn transfer_before_deactivating(&self) -> Option<&str> {
        self.session
            .as_ref()
            .map(|session| &session.organization)
            .filter(|organization| organization.role == OrganizationRole::Owner)
            .map(|organization| organization.name.as_str())
    }

    pub(super) fn open_deactivation(&mut self) -> Vec<Command> {
        if self.transfer_before_deactivating().is_none()
            && let Some(page) = self.account_page_mut()
            && page.deactivation.is_none()
        {
            page.deactivation = Some(Deactivation::default());
        }
        Vec::new()
    }

    pub(super) fn deactivation_password_typed(&mut self, value: String) -> Vec<Command> {
        if let Some(dialog) = self
            .account_page_mut()
            .and_then(|page| page.deactivation.as_mut())
            && !dialog.is_sending()
        {
            dialog.password = value;
            dialog.problem = None;
        }
        Vec::new()
    }

    /// Unless it is on its way: its answer belongs there.
    pub(super) fn close_deactivation(&mut self) {
        if let Some(page) = self.account_page_mut()
            && page
                .deactivation
                .as_ref()
                .is_some_and(|dialog| !dialog.is_sending())
        {
            page.deactivation = None;
        }
    }

    pub(super) fn confirm_deactivation(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(dialog) = self
            .account_page_mut()
            .and_then(|page| page.deactivation.as_mut())
        else {
            return Vec::new();
        };
        if dialog.is_sending() {
            return Vec::new();
        }
        if dialog.password.is_empty() {
            dialog.problem = Some(DeactivationProblem::PasswordMissing);
            return Vec::new();
        }
        dialog.pending = Some(ticket);
        dialog.problem = None;
        vec![Command::DeactivateAccount {
            ticket,
            password: dialog.password.clone(),
        }]
    }

    /// Deactivated, no session of the person is left, this one included:
    /// out, whatever the screen the answer finds.
    pub(super) fn account_deactivated(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        let error = match answer {
            Ok(()) if self.session.is_none() || ticket.0 <= self.session_began => {
                return Vec::new();
            }
            Ok(()) => {
                // As a sign-out the server confirmed (see `logged_in`).
                self.signed_out_at = self.signed_out_at.max(ticket.0);
                let mut commands = self.logged_out();
                if let Screen::Login(form) = &mut self.screen {
                    form.notice = Some(LoginNotice::Deactivated);
                }
                commands.extend(self.ask_me_again());
                return commands;
            }
            Err(error) => error,
        };
        if self.ended(ticket, &error) {
            return Vec::new();
        }
        let Some(page) = self.account_page_mut() else {
            return Vec::new();
        };
        let Some(dialog) = page
            .deactivation
            .as_mut()
            .filter(|dialog| dialog.pending == Some(ticket))
        else {
            return Vec::new();
        };
        dialog.pending = None;
        dialog.problem = Some(match error.code() {
            // They were given the ownership meanwhile: the page says what
            // to do first, in the place of the button.
            Some("owner_must_transfer") => {
                page.deactivation = None;
                return self.follow_own_role(OrganizationRole::Owner);
            }
            Some("wrong_current_password") => {
                dialog.password.clear();
                DeactivationProblem::WrongPassword
            }
            Some("too_many_attempts") => DeactivationProblem::TooManyAttempts,
            _ => DeactivationProblem::Failed(error.failure()),
        });
        Vec::new()
    }
}
