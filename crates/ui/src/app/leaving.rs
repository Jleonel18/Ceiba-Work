//! Leaving the organization on one's own (E18-9, D109).

use super::switching::working_in;
use super::{App, Command, Departure, DepartureKind, Ticket};
use crate::gateway::{GatewayError, OrganizationId};
use crate::screens::account::Loadable;
use crate::screens::administration::NamedProject;
use crate::screens::organization::{
    LeaveDialog, LeaveNotice, OrganizationDialog, OrganizationNotice,
};

impl App {
    fn leave_dialog_mut(&mut self) -> Option<&mut LeaveDialog> {
        match &mut self.organization_page_mut()?.dialog {
            Some(OrganizationDialog::Leave(window)) => Some(window),
            _ => None,
        }
    }

    /// Opens the window and asks which projects pass to the owner. Anyone
    /// but the owner leaves, whether or not they manage the people.
    pub(super) fn open_leave_organization(&mut self) -> Vec<Command> {
        let Some(session) = self.session.as_ref().filter(|_| !self.is_local()) else {
            return Vec::new();
        };
        let organization = session.organization.id.clone();
        let account = session.account_id.clone();
        let is_the_only_one = session.others.is_empty();
        let ticket = self.ticket();
        let Some(page) = self.organization_page_mut() else {
            return Vec::new();
        };
        if page.dialog.is_some() || !page.role.may_leave() {
            return Vec::new();
        }
        let window = LeaveDialog::new(ticket, is_the_only_one);
        page.dialog = Some(OrganizationDialog::Leave(window));
        page.notice = None;
        page.projects.notice = None;
        self.ownership.notice = None;
        vec![Command::LoadSoleAdminProjects(
            ticket,
            organization,
            account,
        )]
    }

    pub(super) fn sole_admin_projects_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<NamedProject>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(window) = self.leave_dialog_mut()
            && window.loading == ticket
        {
            window.projects = match answer {
                Ok(projects) => Loadable::Loaded(projects),
                Err(_) => Loadable::Failed,
            };
        }
        Vec::new()
    }

    pub(super) fn submit_leave(
        &mut self,
        ticket: Ticket,
        organization: OrganizationId,
    ) -> Vec<Command> {
        let Some(window) = self.leave_dialog_mut() else {
            return Vec::new();
        };
        if !window.is_ready() {
            return Vec::new();
        }
        window.pending = Some(ticket);
        window.notice = None;
        vec![Command::LeaveOrganization(ticket, organization)]
    }

    /// Whatever page they are on by now, whoever left is out. Any refusal or
    /// lost answer that may hide that they are out asks who they are, which
    /// tells (see [`Self::me_refreshed`]).
    pub(super) fn organization_left(
        &mut self,
        ticket: Ticket,
        organization: &OrganizationId,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let error = match answer {
            Ok(()) => return self.now_out_of(ticket, organization),
            Err(error) => error,
        };
        let asked_here = self.sent_dialog(ticket).is_some();
        if error.code() == Some("owner_must_transfer") {
            if !asked_here {
                return Vec::new();
            }
            if let Some(page) = self.organization_page_mut() {
                page.dialog = None;
                page.notice = Some(OrganizationNotice::OwnerMustTransfer);
            }
            return self.reload_members();
        }
        if let Some(window) = self.leave_dialog_mut().filter(|_| asked_here) {
            window.in_doubt = Some(match error.code() {
                Some("changed_meanwhile" | "not_allowed") => LeaveNotice::ChangedMeanwhile,
                _ => LeaveNotice::Failed(error.failure()),
            });
        }
        let commands = self.refresh_me();
        if commands.is_empty() {
            self.still_in_the_organization();
        }
        commands
    }

    fn now_out_of(&mut self, ticket: Ticket, organization: &OrganizationId) -> Vec<Command> {
        let Some(session) = &mut self.session else {
            return Vec::new();
        };
        if ticket.0 <= self.session_began {
            // Sent before this session, maybe by someone else.
            return self.refresh_me();
        }
        if session.organization.id != *organization {
            session.others.retain(|other| other.id != *organization);
            return Vec::new();
        }
        let departure = Departure {
            organization: session.organization.name.clone(),
            kind: DepartureKind::Left,
        };
        let next = working_in(&session.others, None);
        self.leave_the_open_one(departure, next)
    }

    /// The window to leave learns that the person is still in, or that it
    /// could not be known: it says why and may be tried again.
    pub(super) fn still_in_the_organization(&mut self) {
        if let Some(window) = self.leave_dialog_mut()
            && let Some(notice) = window.in_doubt.take()
        {
            window.pending = None;
            window.notice = Some(notice);
        }
    }
}
