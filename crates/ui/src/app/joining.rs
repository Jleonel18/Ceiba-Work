//! Joining another organization with its team code (E18-2, D105).

use super::{App, Command, Route, Screen, Session, Ticket};
use crate::gateway::{GatewayError, JoinedOrganization, MyOrganization, OrganizationRole};
use crate::screens::join_organization::{JoinOrganizationDialog, JoinOrganizationNotice};
use crate::screens::login::{LoginForm, LoginNotice};

impl App {
    /// The window to join another organization, over whatever screen.
    pub fn join_organization(&self) -> Option<&JoinOrganizationDialog> {
        self.joining.as_ref()
    }

    /// Joining makes the person belong to two organizations: with one where
    /// they work already, and not when they were expelled from the only one.
    pub fn joins_a_second_organization(&self) -> bool {
        self.session.is_some()
    }

    pub(super) fn open_joining(&mut self) -> Vec<Command> {
        let someone = self.session.is_some() && !self.is_local()
            || matches!(self.screen, Screen::NotInOrganization { .. });
        if someone && self.joining.is_none() {
            self.joining = Some(JoinOrganizationDialog::default());
        }
        Vec::new()
    }

    pub(super) fn joining_code_typed(&mut self, code: String) -> Vec<Command> {
        if let Some(dialog) = &mut self.joining
            && !dialog.is_sending()
        {
            if !code.trim().is_empty() {
                dialog.missing = false;
            }
            dialog.code = code;
        }
        Vec::new()
    }

    /// Unless it is on its way: its answer belongs there.
    pub(super) fn close_joining(&mut self) -> Vec<Command> {
        if self.joining.as_ref().is_some_and(|it| !it.is_sending()) {
            self.joining = None;
        }
        Vec::new()
    }

    pub(super) fn submit_joining(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(dialog) = &mut self.joining else {
            return Vec::new();
        };
        if dialog.is_sending() {
            return Vec::new();
        }
        if dialog.code.trim().is_empty() {
            dialog.missing = true;
            return Vec::new();
        }
        dialog.pending = Some(ticket);
        dialog.notice = None;
        vec![Command::JoinOrganization(
            ticket,
            dialog.code.trim().to_owned(),
        )]
    }

    /// Joined: the new organization opens, on «Mis proyectos».
    pub(super) fn joined_organization(
        &mut self,
        ticket: Ticket,
        answer: Result<JoinedOrganization, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        // The window goes with the session: without it, whoever asked is
        // not the one here now.
        let Some(dialog) = &mut self.joining else {
            return Vec::new();
        };
        if dialog.pending != Some(ticket) {
            return Vec::new();
        }
        let error = match answer {
            Ok(joined) => {
                self.route = Route::Projects;
                let Some(session) = self.session.take() else {
                    // Expelled from the only one: who they are is asked,
                    // and the window waits for it.
                    return vec![self.load_me(false)];
                };
                return self.open_session(Session {
                    organization: MyOrganization {
                        id: joined.id,
                        name: joined.name,
                        role: OrganizationRole::Member,
                        expelled: false,
                    },
                    ..session
                });
            }
            Err(error) => error,
        };
        dialog.pending = None;
        dialog.notice = Some(match error.code() {
            Some("invalid_team_code") => JoinOrganizationNotice::WrongCode,
            Some("already_organization_member") => {
                // A retry after an answer that got lost: the person is in,
                // and had no organization to work in.
                if self.session.is_none() {
                    dialog.pending = Some(ticket);
                    self.route = Route::Projects;
                    return vec![self.load_me(false)];
                }
                JoinOrganizationNotice::AlreadyMember
            }
            Some("expelled_from_organization") => JoinOrganizationNotice::Expelled,
            // The screen of the expelled has no session for `ended`.
            Some("invalid_session") if self.session.is_none() => {
                self.joining = None;
                self.route = Route::Login;
                self.screen = Screen::Login(LoginForm {
                    notice: Some(LoginNotice::SessionEnded),
                    ..LoginForm::default()
                });
                return Vec::new();
            }
            _ => JoinOrganizationNotice::Failed(error.failure()),
        });
        Vec::new()
    }
}
