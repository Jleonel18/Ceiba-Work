//! The tab «Organización» (E1-5 to E1-8), and what the pages with dialogs
//! share: confirming, closing, copying and retrying (D36).

use super::{App, Command, Screen, Ticket};
use crate::gateway::{GatewayError, IssuedResetCode, OrganizationMember};
use crate::screens::account::Loadable;
use crate::screens::organization::{
    CopyTarget, OrganizationDialog, OrganizationNotice, OrganizationPage, ResetCodeNotice,
};
use crate::screens::project::{ProjectDialog, ProjectTab, ProjectView};

impl App {
    fn organization_page_mut(&mut self) -> Option<&mut OrganizationPage> {
        match &mut self.screen {
            Screen::Organization(page) => Some(page),
            _ => None,
        }
    }

    /// Loads the people, and the team code for those who manage them.
    pub(super) fn load_organization(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let members = self.ticket();
        let code = self.ticket();
        let Some(page) = self.organization_page_mut() else {
            return Vec::new();
        };
        page.loading = Some(members);
        let mut commands = vec![Command::LoadMembers(members, organization.clone())];
        if page.manages() && page.team_code.is_none() {
            page.code_loading = Some(code);
            commands.push(Command::LoadTeamCode(code, organization));
        }
        commands
    }

    fn reload_members(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.organization_page_mut() else {
            return Vec::new();
        };
        page.loading = Some(ticket);
        vec![Command::LoadMembers(ticket, organization)]
    }

    pub(super) fn members_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<OrganizationMember>, GatewayError>,
    ) -> Vec<Command> {
        if !matches!(&self.screen, Screen::Organization(page) if page.loading == Some(ticket)) {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(page) = self.organization_page_mut() {
            page.loading = None;
            page.members = match answer {
                Ok(members) => Loadable::Loaded(members),
                Err(_) => Loadable::Failed,
            };
        }
        Vec::new()
    }

    pub(super) fn team_code_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<String, GatewayError>,
    ) -> Vec<Command> {
        if let Some(page) = self.organization_page_mut()
            && page.code_loading == Some(ticket)
        {
            page.code_loading = None;
            page.code_failed = answer.is_err();
            if let Ok(code) = answer {
                page.team_code = Some(code);
            }
        }
        Vec::new()
    }

    fn open_organization_dialog(&mut self, dialog: OrganizationDialog) -> Vec<Command> {
        if let Some(page) = self.organization_page_mut()
            && page.dialog.is_none()
            && page.manages()
        {
            page.dialog = Some(dialog);
            page.notice = None;
        }
        Vec::new()
    }

    pub(super) fn open_expel(&mut self, username: String) -> Vec<Command> {
        self.open_organization_dialog(OrganizationDialog::Expel {
            username,
            pending: None,
        })
    }

    pub(super) fn open_reset_code(&mut self, username: String) -> Vec<Command> {
        self.open_organization_dialog(OrganizationDialog::ResetCode {
            username,
            pending: None,
            issued: None,
            notice: None,
        })
    }

    pub(super) fn open_regenerate_team_code(&mut self) -> Vec<Command> {
        self.open_organization_dialog(OrganizationDialog::RegenerateTeamCode { pending: None })
    }

    pub(super) fn readmit(&mut self, username: String) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.organization_page_mut() else {
            return Vec::new();
        };
        if page.readmitting.is_some() || !page.manages() {
            return Vec::new();
        }
        page.readmitting = Some((ticket, username.clone()));
        page.notice = None;
        vec![Command::Readmit(ticket, organization, username)]
    }

    /// The main button of the open dialog, on any page.
    pub(super) fn confirm_dialog(&mut self) -> Vec<Command> {
        // The confirmation of a column belongs to the board tab only.
        if self
            .project_page_mut()
            .is_some_and(|page| page.tab == ProjectTab::Board && page.board.removing.is_some())
        {
            return self.remove_column();
        }
        if self
            .project_page_mut()
            .is_some_and(|page| page.tab == ProjectTab::Board && page.board.changing_mode.is_some())
        {
            return self.change_board_mode();
        }
        if matches!(self.screen, Screen::Project(_)) {
            return self.confirm_project_dialog();
        }
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.organization_page_mut() else {
            return Vec::new();
        };
        let Some(dialog) = &mut page.dialog else {
            return Vec::new();
        };
        if dialog.is_sending() {
            return Vec::new();
        }
        match dialog {
            OrganizationDialog::Expel { username, pending } => {
                *pending = Some(ticket);
                vec![Command::Expel(ticket, organization, username.clone())]
            }
            OrganizationDialog::ResetCode {
                username,
                pending,
                issued,
                notice,
            } => {
                // «Listo» once the code is shown closes it.
                if issued.is_some() {
                    page.dialog = None;
                    page.copied = None;
                    return Vec::new();
                }
                *pending = Some(ticket);
                *notice = None;
                vec![Command::IssueResetCode(
                    ticket,
                    organization,
                    username.clone(),
                )]
            }
            OrganizationDialog::RegenerateTeamCode { pending } => {
                *pending = Some(ticket);
                vec![Command::RegenerateTeamCode(ticket, organization)]
            }
        }
    }

    /// Cancel, the close button or Escape: a dialog whose request is on
    /// its way stays, its answer belongs there.
    pub(super) fn close_page_dialog(&mut self) {
        if let Some(board) = self.board_mut() {
            board.menu = None;
            board.leave_mode_dialog();
            if !board
                .removing
                .as_ref()
                .is_some_and(|removing| removing.is_sending())
            {
                board.removing = None;
            }
            // Nor the window of the columns (E5-5).
            if !board
                .arranging
                .as_ref()
                .is_some_and(|draft| draft.is_sending())
            {
                board.arranging = None;
            }
            // Escape on the modal of a new issue, unless it is on its way.
            if board
                .creating
                .as_ref()
                .is_some_and(|form| !form.is_sending())
            {
                board.creating = None;
            }
        }
        match &mut self.screen {
            Screen::Organization(page)
                if page
                    .dialog
                    .as_ref()
                    .is_some_and(|dialog| !dialog.is_sending()) =>
            {
                page.dialog = None;
                page.copied = None;
            }
            Screen::Project(ProjectView::Loaded(page))
                if page
                    .dialog
                    .as_ref()
                    .is_some_and(|dialog| !dialog.is_sending()) =>
            {
                page.dialog = None;
            }
            _ => {}
        }
    }

    /// Takes the answer of a dialog's request: the dialog, if it is the one
    /// that sent it.
    fn sent_dialog(&mut self, ticket: Ticket) -> Option<OrganizationDialog> {
        let page = self.organization_page_mut()?;
        let sent = match &page.dialog {
            Some(
                OrganizationDialog::Expel { pending, .. }
                | OrganizationDialog::ResetCode { pending, .. }
                | OrganizationDialog::RegenerateTeamCode { pending },
            ) => *pending == Some(ticket),
            None => false,
        };
        if sent { page.dialog.clone() } else { None }
    }

    /// The notice of an error that is no dialog's: the list may have
    /// changed, so it is loaded again.
    fn organization_failed(&mut self, error: &GatewayError) -> Vec<Command> {
        let notice = match error.code() {
            Some("changed_meanwhile") => OrganizationNotice::ChangedMeanwhile,
            Some("not_allowed") => OrganizationNotice::NotAllowed,
            _ => OrganizationNotice::Failed(error.failure()),
        };
        if let Some(page) = self.organization_page_mut() {
            // A dialog whose own request is on its way keeps it: its answer
            // belongs there, whatever else failed meanwhile.
            if page
                .dialog
                .as_ref()
                .is_some_and(|dialog| !dialog.is_sending())
            {
                page.dialog = None;
            }
            page.notice = Some(notice);
        }
        self.reload_members()
    }

    pub(super) fn expelled(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.sent_dialog(ticket).is_none() {
            return Vec::new();
        }
        match answer {
            Ok(()) => {
                if let Some(page) = self.organization_page_mut() {
                    page.dialog = None;
                }
                self.reload_members()
            }
            Err(error) => self.dialog_failed(&error),
        }
    }

    pub(super) fn readmitted(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.organization_page_mut() else {
            return Vec::new();
        };
        let Some((pending, username)) = page.readmitting.clone() else {
            return Vec::new();
        };
        if pending != ticket {
            return Vec::new();
        }
        page.readmitting = None;
        match answer {
            Ok(()) => {
                page.notice = Some(OrganizationNotice::Readmitted(username));
                self.reload_members()
            }
            Err(error) => self.organization_failed(&error),
        }
    }

    pub(super) fn reset_code_issued(
        &mut self,
        ticket: Ticket,
        answer: Result<IssuedResetCode, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.sent_dialog(ticket).is_none() {
            return Vec::new();
        }
        let Some(page) = self.organization_page_mut() else {
            return Vec::new();
        };
        if let Some(OrganizationDialog::ResetCode {
            pending,
            issued,
            notice,
            ..
        }) = &mut page.dialog
        {
            *pending = None;
            match answer {
                Ok(code) => *issued = Some(code),
                Err(error) => {
                    *notice = Some(match error.code() {
                        Some("belongs_to_another_organization") => {
                            ResetCodeNotice::OtherOrganization
                        }
                        _ => ResetCodeNotice::Failed(error.failure()),
                    });
                }
            }
        }
        Vec::new()
    }

    pub(super) fn team_code_regenerated(
        &mut self,
        ticket: Ticket,
        answer: Result<String, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if self.sent_dialog(ticket).is_none() {
            return Vec::new();
        }
        match answer {
            Ok(code) => {
                if let Some(page) = self.organization_page_mut() {
                    page.dialog = None;
                    page.team_code = Some(code);
                    page.copied = None;
                    // A load still on its way would bring the old code back.
                    page.code_loading = None;
                    page.code_failed = false;
                }
                Vec::new()
            }
            Err(error) => self.dialog_failed(&error),
        }
    }

    /// The open dialog's own request failed: it closes, so the notice on
    /// the page can be read and the action tried again.
    fn dialog_failed(&mut self, error: &GatewayError) -> Vec<Command> {
        if let Some(page) = self.organization_page_mut() {
            page.dialog = None;
            page.copied = None;
        }
        self.organization_failed(error)
    }

    /// Copies a code on screen to the clipboard.
    pub(super) fn copy(&mut self, target: CopyTarget) -> Vec<Command> {
        match self.copy_text(target) {
            Some(text) => vec![Command::Copy(target, text)],
            None => Vec::new(),
        }
    }

    /// The code a «Copiar» button copies, as it is on screen now.
    pub(super) fn copy_text(&self, target: CopyTarget) -> Option<String> {
        match (&self.screen, target) {
            (Screen::Organization(page), CopyTarget::TeamCode) => page.team_code.clone(),
            (Screen::Organization(page), CopyTarget::ResetCode) => match &page.dialog {
                Some(OrganizationDialog::ResetCode {
                    issued: Some(issued),
                    ..
                }) => Some(issued.code.clone()),
                _ => None,
            },
            (Screen::Project(ProjectView::Loaded(page)), CopyTarget::ProjectCode) => {
                page.code.clone()
            }
            (Screen::Account(page), CopyTarget::AssistantCommand) => page.assistant.command(),
            (_, CopyTarget::FailureCode(id)) => Some(id.to_string()),
            _ => None,
        }
    }

    /// «Reintentar» on the team code or the project code.
    pub(super) fn reload_code(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        match &mut self.screen {
            Screen::Organization(page) if page.code_failed => {
                page.code_failed = false;
                page.code_loading = Some(ticket);
                vec![Command::LoadTeamCode(ticket, organization)]
            }
            Screen::Project(ProjectView::Loaded(page)) if page.code_failed => {
                page.code_failed = false;
                page.code_loading = Some(ticket);
                vec![Command::LoadProjectCode(
                    ticket,
                    organization,
                    page.project.id.clone(),
                )]
            }
            _ => Vec::new(),
        }
    }

    /// «Reintentar» on a page that failed to load.
    pub(super) fn retry_page(&mut self) -> Vec<Command> {
        match &self.screen {
            Screen::Account(page) => {
                let sessions = page.sessions == Loadable::Failed;
                let tokens = page.assistant.tokens == Loadable::Failed;
                let emails = page.emails.settings == Loadable::Failed;
                let mut commands = Vec::new();
                if emails {
                    if let Some(page) = self.account_page_mut() {
                        page.emails.settings = Loadable::Loading;
                    }
                    commands.extend(self.reload_emails());
                }
                if sessions {
                    if let Some(page) = self.account_page_mut() {
                        page.sessions = Loadable::Loading;
                    }
                    commands.extend(self.reload_sessions());
                }
                if tokens {
                    if let Some(page) = self.account_page_mut() {
                        page.assistant.tokens = Loadable::Loading;
                    }
                    commands.extend(self.reload_access_tokens());
                }
                commands
            }
            Screen::Organization(page) if page.members == Loadable::Failed => {
                if let Some(page) = self.organization_page_mut() {
                    page.members = Loadable::Loading;
                }
                self.reload_members()
            }
            Screen::Project(ProjectView::Loaded(page))
                if page.tab == ProjectTab::GitHub && page.github.state == Loadable::Failed =>
            {
                self.load_github()
            }
            Screen::Project(ProjectView::Loaded(page))
                if page.tab == ProjectTab::Ai && page.ai.state == Loadable::Failed =>
            {
                self.load_ai()
            }
            Screen::Project(ProjectView::Loaded(page))
                if page.tab == ProjectTab::Plugins && page.plugins.state == Loadable::Failed =>
            {
                self.load_project_plugins()
            }
            Screen::Project(ProjectView::Loaded(page)) if page.members == Loadable::Failed => {
                self.load_project_members()
            }
            _ => Vec::new(),
        }
    }

    /// The dialog of the project page, to change what it holds.
    pub(super) fn project_dialog_mut(&mut self) -> Option<&mut ProjectDialog> {
        match &mut self.screen {
            Screen::Project(ProjectView::Loaded(page)) => page.dialog.as_mut(),
            _ => None,
        }
    }
}
