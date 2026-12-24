//! Changing the name, the key and the description of a project (E2-4), and
//! deleting it (E2-3; D68).

use super::{App, Command, Msg, Route, Ticket};
use crate::gateway::{GatewayError, OpenedProject, OrganizationId, ProjectId};
use crate::screens::create::{KeyError, NameError};
use crate::screens::project::{
    DescriptionError, DetailsNotice, ProjectDialog, ProjectForm, ProjectPage, RulesForm,
};

impl App {
    pub(super) fn open_edit_project(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let form = ProjectForm::of(&page.project);
        self.open_project_dialog(ProjectDialog::Edit(form))
    }

    /// «Reglas»: only for who manages the project, as the other dialogs.
    pub(super) fn open_project_rules(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let form = RulesForm::of(&page.project);
        self.open_project_dialog(ProjectDialog::Rules(form))
    }

    pub(super) fn open_delete_project(&mut self) -> Vec<Command> {
        self.open_project_dialog(ProjectDialog::Delete {
            typed: String::new(),
            mismatch: false,
            failure: None,
            pending: None,
        })
    }

    /// The form that changes the project, unless it is on its way.
    pub(super) fn project_form_mut(&mut self) -> Option<&mut ProjectForm> {
        match self.project_dialog_mut() {
            Some(ProjectDialog::Edit(form)) if form.pending.is_none() => Some(form),
            _ => None,
        }
    }

    pub(super) fn type_deleted_key(&mut self, key: String) {
        if let Some(ProjectDialog::Delete {
            typed,
            mismatch,
            pending: None,
            ..
        }) = self.project_dialog_mut()
        {
            *typed = key;
            *mismatch = false;
        }
    }

    pub(super) fn project_edited(
        &mut self,
        ticket: Ticket,
        answer: Result<OpenedProject, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.sent_project_dialog(ticket).is_none() {
            return Vec::new();
        }
        let error = match answer {
            Ok(edited) => {
                let Some(page) = self.project_page_mut() else {
                    return Vec::new();
                };
                page.dialog = None;
                return self.show_project(edited);
            }
            Err(error) => error,
        };
        if error.code() == Some("project_not_found") {
            // Deleted meanwhile, or one is no longer in it: the page says so.
            return self.reopen_project();
        }
        if error.code() == Some("changed_meanwhile") {
            // The form waits for the project as it is now.
            let commands = self.refresh_project();
            if let Some(page) = self.project_page_mut() {
                let refreshing = page.refreshing;
                let changed = Some(DetailsNotice::ChangedMeanwhile);
                match &mut page.dialog {
                    Some(ProjectDialog::Edit(form)) => {
                        form.pending = refreshing;
                        form.notice = changed;
                    }
                    Some(ProjectDialog::Rules(form)) => {
                        form.pending = refreshing;
                        form.notice = changed;
                    }
                    _ => {}
                }
            }
            return commands;
        }
        if let Some(ProjectDialog::Rules(form)) = self.project_dialog_mut() {
            form.pending = None;
            form.notice = Some(DetailsNotice::Failed(error.failure()));
        }
        if let Some(ProjectDialog::Edit(form)) = self.project_dialog_mut() {
            form.pending = None;
            match error.code() {
                Some("project_name_missing") => form.name_error = Some(NameError::Missing),
                Some("project_name_too_long") => form.name_error = Some(NameError::TooLong),
                Some("project_description_too_long") => {
                    form.description_error = Some(DescriptionError::TooLong);
                }
                Some("project_description_invalid_character") => {
                    form.description_error = Some(DescriptionError::InvalidCharacter);
                }
                Some(code) if KeyError::of(code, &form.key).is_some() => {
                    form.key_error = KeyError::of(code, &form.key);
                }
                _ => form.notice = Some(DetailsNotice::Failed(error.failure())),
            }
        }
        Vec::new()
    }

    /// Shows the project as the server has it now. With another role or
    /// another key the page is built again: what it offers depends on the
    /// role, and the keys of its issues on the key of the project.
    pub(super) fn show_project(&mut self, project: OpenedProject) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let dialog = page.dialog.take().map(|dialog| dialog.refilled(&project));
        if project.role == page.project.role && project.key == page.project.key {
            page.project = project;
            page.dialog = dialog;
            return Vec::new();
        }
        let notice = page.notice.take();
        let board_notice = page.board.notice.take();
        // A card refused because the role changed says so on the new page
        // too (E5-4, D54).
        let card_notice = page.board.card_move_notice.take();
        let tab = page.tab;
        // What was said with the AI does not depend on the role (D76).
        let ai = std::mem::take(&mut page.ai);
        // Nor does how the timeline is looked at; its notice says why the
        // role is asked for again (D77).
        let timeline = std::mem::take(&mut page.timeline);
        // A change of a plugin may be on its way (D80).
        let plugins = std::mem::take(&mut page.plugins);
        *page = ProjectPage::new(project, tab);
        page.ai = ai;
        page.plugins = plugins;
        page.timeline = timeline;
        page.notice = notice;
        page.board.notice = board_notice;
        page.board.card_move_notice = card_notice;
        if page.manages() {
            page.dialog = dialog.filter(|dialog| {
                matches!(dialog, ProjectDialog::Edit(_) | ProjectDialog::Rules(_))
            });
        }
        let mut commands = self.load_tab();
        commands.extend(self.learn_github());
        commands.extend(self.learn_ai());
        commands.extend(self.learn_project_plugins());
        commands
    }

    pub(super) fn project_deleted(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.sent_project_dialog(ticket).is_none() {
            return Vec::new();
        }
        match answer {
            Ok(()) => self.leave_deleted_project(),
            // Someone else deleted it, or the answer of an earlier attempt
            // was lost.
            Err(error) if error.code() == Some("project_not_found") => self.leave_deleted_project(),
            Err(error) => {
                if let Some(ProjectDialog::Delete {
                    failure, pending, ..
                }) = self.project_dialog_mut()
                {
                    *pending = None;
                    *failure = Some(error.failure());
                }
                Vec::new()
            }
        }
    }

    fn leave_deleted_project(&mut self) -> Vec<Command> {
        self.last_opened = None;
        self.update(Msg::Navigate(Route::Projects))
    }
}

/// Confirms the form: `None` when it cannot be sent, with its errors on it.
pub(super) fn send_form(
    form: &mut ProjectForm,
    ticket: Ticket,
    organization: OrganizationId,
    project: ProjectId,
) -> Option<Command> {
    form.name_error = form.name.trim().is_empty().then_some(NameError::Missing);
    form.key_error = form.key.trim().is_empty().then_some(KeyError::Missing);
    form.description_error = None;
    form.notice = None;
    if form.name_error.is_some() || form.key_error.is_some() {
        return None;
    }
    form.pending = Some(ticket);
    Some(Command::EditProject(
        ticket,
        organization,
        project,
        form.edit(),
    ))
}
