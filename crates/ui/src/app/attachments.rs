//! The files of an issue in its panel (E4-6, D82).

use super::{App, Command, Screen, Ticket};
use crate::gateway::{
    FileContent, GatewayError, IssueAttachment, IssueId, MAX_ATTACHMENT_BYTES, OrganizationId,
    ProjectId,
};
use crate::screens::account::Loadable;
use crate::screens::board::{IssueAttachmentNotice, IssuePanel};
use crate::screens::project::ProjectView;

impl App {
    /// The panel, when what was pressed in it may be done: the person writes
    /// in the project and no file is on its way or being removed.
    fn panel_to_change_files(&mut self) -> Option<&mut IssuePanel> {
        let page = self.project_page_mut()?;
        if !page.writes() {
            return None;
        }
        page.board
            .panel
            .as_mut()
            .filter(|panel| !panel.is_attaching() && !panel.is_removing_attachment())
    }

    fn panel_mut(&mut self) -> Option<&mut IssuePanel> {
        self.board_mut()?.panel.as_mut()
    }

    /// Asks for the files of the issue in the panel. Only the newest answer
    /// is taken, as with the comments.
    pub(super) fn load_attachments(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(panel) = page.board.panel.as_mut() else {
            return Vec::new();
        };
        panel.attachments_loading = Some(ticket);
        let issue = panel.issue.clone();
        vec![Command::LoadAttachments(
            ticket,
            organization,
            project,
            issue,
        )]
    }

    pub(super) fn attachments_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<IssueAttachment>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(panel) = self.panel_mut()
            && panel.attachments_loading == Some(ticket)
        {
            panel.attachments_loading = None;
            panel.attachments = match answer {
                Ok(attachments) => Loadable::Loaded(attachments),
                Err(_) => Loadable::Failed,
            };
        }
        Vec::new()
    }

    /// Says why a chosen file will not be sent, if the panel is still the
    /// one of the issue it was chosen for.
    pub(super) fn refuse_attachment(
        &mut self,
        issue: &IssueId,
        notice: IssueAttachmentNotice,
    ) -> Vec<Command> {
        if let Some(panel) = self.panel_to_change_files()
            && panel.issue == *issue
        {
            panel.attachment_notice = Some(notice);
        }
        Vec::new()
    }

    /// Sends a chosen file, one at a time. Reading it takes a moment: if the
    /// panel is of another issue by then, it is not sent.
    pub(super) fn attach_file(
        &mut self,
        issue: &IssueId,
        name: String,
        content: FileContent,
    ) -> Vec<Command> {
        if content.size() > MAX_ATTACHMENT_BYTES {
            return self.refuse_attachment(issue, IssueAttachmentNotice::TooLarge);
        }
        if content.size() == 0 {
            return self.refuse_attachment(issue, IssueAttachmentNotice::Empty);
        }
        let Some((organization, project)) = self.place() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(panel) = self.panel_to_change_files() else {
            return Vec::new();
        };
        if panel.issue != *issue {
            return Vec::new();
        }
        panel.attaching = Some(ticket);
        panel.attachment_notice = None;
        vec![Command::AttachFile {
            ticket,
            organization,
            project,
            issue: issue.clone(),
            name,
            content,
        }]
    }

    pub(super) fn file_attached(
        &mut self,
        ticket: Ticket,
        answer: Result<IssueAttachment, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(panel) = self.panel_mut() else {
            return Vec::new();
        };
        if panel.attaching != Some(ticket) {
            return Vec::new();
        }
        panel.attaching = None;
        let error = match answer {
            Ok(attachment) => {
                // Added only to a whole list that no read on its way could
                // bring back without it; otherwise the files are read again.
                let mut commands = if panel.attachments_loading.is_none()
                    && let Loadable::Loaded(attachments) = &mut panel.attachments
                {
                    if !attachments.iter().any(|known| known.id == attachment.id) {
                        attachments.push(attachment);
                    }
                    Vec::new()
                } else {
                    self.load_attachments()
                };
                commands.extend(self.reload_open_history());
                return commands;
            }
            Err(error) => error,
        };
        use IssueAttachmentNotice as Notice;
        // It may have been saved: never sent again by itself.
        if error.outcome_unknown() {
            panel.attachment_notice = Some(Notice::Unreachable);
            return self.read_files_again();
        }
        let notice = match error.code() {
            Some("payload_too_large") => Notice::TooLarge,
            Some("attachment_empty") => Notice::Empty,
            Some("attachment_name_missing" | "attachment_name_invalid") => Notice::NameInvalid,
            Some("attachment_name_too_long") => Notice::NameTooLong,
            // The list may not show yet what others attached.
            Some("too_many_attachments") => {
                panel.attachment_notice = Some(Notice::TooMany);
                return self.load_attachments();
            }
            Some("organization_attachments_full") => Notice::OrganizationFull,
            Some("too_many_requests") => Notice::TooFast,
            _ => return self.files_refused(&error),
        };
        panel.attachment_notice = Some(notice);
        Vec::new()
    }

    /// «Quitar» in a file: it is asked first.
    pub(super) fn ask_to_remove_attachment(&mut self, attachment: String) -> Vec<Command> {
        if let Some(panel) = self.panel_to_change_files()
            && matches!(&panel.attachments, Loadable::Loaded(known)
                if known.iter().any(|one| one.id == attachment))
        {
            panel.removing = Some(attachment);
            panel.attachment_notice = None;
        }
        Vec::new()
    }

    pub(super) fn keep_attachment(&mut self) -> Vec<Command> {
        if let Some(panel) = self.panel_to_change_files() {
            panel.removing = None;
        }
        Vec::new()
    }

    pub(super) fn remove_attachment(&mut self) -> Vec<Command> {
        let Some((organization, project)) = self.place() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(panel) = self.panel_to_change_files() else {
            return Vec::new();
        };
        let Some(attachment) = panel.removing.clone() else {
            return Vec::new();
        };
        panel.removing_attachment = Some(ticket);
        let issue = panel.issue.clone();
        vec![Command::RemoveAttachment(
            ticket,
            organization,
            project,
            issue,
            attachment,
        )]
    }

    pub(super) fn attachment_removed(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(panel) = self.panel_mut() else {
            return Vec::new();
        };
        if panel.removing_attachment != Some(ticket) {
            return Vec::new();
        }
        panel.removing_attachment = None;
        let removed = panel.removing.take();
        let error = match answer {
            Ok(()) => None,
            // Someone removed it before: it is gone, as asked.
            Err(error) if error.code() == Some("attachment_not_found") => None,
            Err(error) => Some(error),
        };
        let Some(error) = error else {
            if let Loadable::Loaded(attachments) = &mut panel.attachments {
                attachments.retain(|known| Some(&known.id) != removed.as_ref());
            }
            // A read on its way may bring it back: it is asked again.
            let mut commands = if panel.attachments_loading.is_some() {
                self.load_attachments()
            } else {
                Vec::new()
            };
            commands.extend(self.reload_open_history());
            return commands;
        };
        if error.outcome_unknown() {
            panel.attachment_notice = Some(IssueAttachmentNotice::RemovalUnreachable);
            return self.read_files_again();
        }
        if error.code() == Some("too_many_requests") {
            panel.attachment_notice = Some(IssueAttachmentNotice::TooFast);
            return Vec::new();
        }
        self.files_refused(&error)
    }

    /// The outcome is unknown: what there is now is read.
    fn read_files_again(&mut self) -> Vec<Command> {
        let mut commands = self.load_attachments();
        commands.extend(self.reload_open_history());
        commands
    }

    /// What attaching and removing answer the same way.
    fn files_refused(&mut self, error: &GatewayError) -> Vec<Command> {
        match error.code() {
            // The role changed: the project is asked for again, and the
            // panel goes with it.
            Some("not_allowed") => {
                if let Some(board) = self.board_mut() {
                    board.panel = None;
                }
                self.refresh_project()
            }
            Some("issue_not_found") => {
                if let Some(board) = self.board_mut() {
                    board.panel = None;
                }
                self.load_issues()
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            _ => {
                if let Some(panel) = self.panel_mut() {
                    panel.attachment_notice = Some(IssueAttachmentNotice::Failed(error.failure()));
                }
                Vec::new()
            }
        }
    }

    fn place(&mut self) -> Option<(OrganizationId, ProjectId)> {
        let organization = self.organization()?;
        let project = self.project_page_mut()?.project.id.clone();
        Some((organization, project))
    }
}
