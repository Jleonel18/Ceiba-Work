//! Changing the name of the organization (E18-8, D108).

use super::{App, Command, Ticket};
use crate::gateway::{GatewayError, NamedOrganization, OrganizationId};
use crate::screens::create::NameError;
use crate::screens::organization::{
    OrganizationDialog, OrganizationNotice, RenameForm, RenameNotice,
};

impl App {
    fn rename_form_mut(&mut self) -> Option<&mut RenameForm> {
        match &mut self.organization_page_mut()?.dialog {
            Some(OrganizationDialog::Rename(form)) => Some(form),
            _ => None,
        }
    }

    pub(super) fn open_rename_organization(&mut self) -> Vec<Command> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        let form = RenameForm::of(session.organization.name.clone());
        self.open_organization_dialog(OrganizationDialog::Rename(form))
    }

    pub(super) fn organization_name_typed(&mut self, name: String) -> Vec<Command> {
        if let Some(form) = self.rename_form_mut()
            && !form.is_sending()
        {
            form.name_error = None;
            form.name = name;
        }
        Vec::new()
    }

    /// The name it has already closes the window: there is nothing to save.
    pub(super) fn submit_rename(
        &mut self,
        ticket: Ticket,
        organization: OrganizationId,
    ) -> Vec<Command> {
        let Some(form) = self.rename_form_mut() else {
            return Vec::new();
        };
        let name = form.name.trim().to_owned();
        if name.is_empty() {
            form.name_error = Some(NameError::Missing);
            return Vec::new();
        }
        let seen = form.seen.clone();
        if name == seen {
            self.close_page_dialog();
            return Vec::new();
        }
        form.pending = Some(ticket);
        form.name_error = None;
        form.notice = None;
        vec![Command::RenameOrganization {
            ticket,
            organization,
            name,
            seen,
        }]
    }

    pub(super) fn organization_renamed(
        &mut self,
        ticket: Ticket,
        answer: Result<NamedOrganization, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        // Wherever the person is by now, it has that name.
        if let (Ok(renamed), Some(session)) = (&answer, &mut self.session) {
            let mut mine = session.others.iter_mut().chain([&mut session.organization]);
            if let Some(one) = mine.find(|one| one.id == renamed.id) {
                one.name.clone_from(&renamed.name);
            }
        }
        if self.sent_dialog(ticket).is_none() {
            return Vec::new();
        }
        let error = match answer {
            Ok(_) => {
                if let Some(page) = self.organization_page_mut() {
                    page.dialog = None;
                    page.notice = Some(OrganizationNotice::Renamed);
                }
                return Vec::new();
            }
            Err(error) => error,
        };
        if error.code() == Some("not_allowed") {
            return self.dialog_failed(&error);
        }
        let Some(form) = self.rename_form_mut() else {
            return Vec::new();
        };
        form.pending = None;
        match error.code() {
            Some("organization_name_missing") => form.name_error = Some(NameError::Missing),
            Some("organization_name_too_long") => form.name_error = Some(NameError::TooLong),
            Some("changed_meanwhile") => {
                form.notice = Some(RenameNotice::ChangedMeanwhile(None));
                // Its name now comes with who the person is.
                return self.refresh_me();
            }
            _ => form.notice = Some(RenameNotice::Failed(error.failure())),
        }
        Vec::new()
    }

    /// The window that waited to know the name learns it: from here on the
    /// person has seen it.
    pub(super) fn current_name_known(&mut self, now: &str) {
        if let Some(form) = self.rename_form_mut()
            && matches!(form.notice, Some(RenameNotice::ChangedMeanwhile(_)))
        {
            form.seen = now.to_owned();
            form.notice = Some(RenameNotice::ChangedMeanwhile(Some(now.to_owned())));
        }
    }
}
