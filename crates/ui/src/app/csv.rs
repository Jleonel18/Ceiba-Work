//! Exporting and importing CSV from the list (E8-5): the two dialogs and what
//! each answer does to the page.

use super::bulk::may_be_done;
use super::{App, Command, Screen, Ticket};
use crate::gateway::{
    FileContent, GatewayError, ImportPreview, ImportReport, MAX_IMPORT_BYTES, ProjectId, Separator,
};
use crate::screens::csv::{
    ExportDialog, ExportError, ImportDialog, ImportError, ImportOutcome, ImportStep,
};
use crate::screens::list::QueryError;
use crate::screens::project::{ProjectPage, ProjectTab, ProjectView};

/// What looking and importing answer when the whole request is refused.
fn import_error(error: &GatewayError) -> ImportError {
    // A proxy in front may refuse a large body with no code of the API.
    if matches!(error, GatewayError::Code { status: 413, .. }) {
        return ImportError::TooLarge;
    }
    match error.code() {
        Some("payload_too_large") => ImportError::TooLarge,
        Some("csv_empty") => ImportError::Empty,
        Some("csv_unreadable") => ImportError::NotCsv,
        Some("csv_no_title_column") => ImportError::NoTitleColumn,
        Some("csv_too_many_rows") => ImportError::TooManyRows,
        Some("too_many_requests") => ImportError::TooFast,
        _ => ImportError::Failed(error.failure()),
    }
}

impl App {
    fn list_page(&mut self) -> Option<&mut ProjectPage> {
        self.project_page_mut()
            .filter(|page| page.tab == ProjectTab::List)
    }

    /// The list, while no other dialog of it is open.
    fn page_for_csv(&mut self) -> Option<&mut ProjectPage> {
        self.list_page().filter(|page| {
            page.list.csv.export.is_none()
                && page.list.csv.import.is_none()
                && page.list.bulk.dialog.is_none()
                && page.list.form.is_none()
                && page.list.removing.is_none()
        })
    }

    pub(super) fn open_export(&mut self) -> Vec<Command> {
        if let Some(page) = self.page_for_csv()
            && page.exports_data()
            && page.list.result.is_some()
        {
            page.list.csv.export = Some(ExportDialog::default());
        }
        Vec::new()
    }

    pub(super) fn choose_separator(&mut self, separator: Separator) -> Vec<Command> {
        if let Some(csv) = self.list_page().map(|page| &mut page.list.csv)
            && let Some(dialog) = &mut csv.export
            && dialog.sending.is_none()
        {
            dialog.error = None;
            csv.separator = Some(separator);
        }
        Vec::new()
    }

    /// Asks once for the file of the query on screen, not the one being
    /// typed.
    pub(super) fn confirm_export(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let language = self.language;
        let Some(page) = self.list_page() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let query = page.list.current.clone();
        let separator = page.list.csv.separator(language);
        let Some(dialog) = &mut page.list.csv.export else {
            return Vec::new();
        };
        if dialog.sending.is_some() {
            return Vec::new();
        }
        dialog.error = None;
        dialog.sending = Some((ticket, query.clone(), language, separator));
        vec![Command::ExportIssues(
            ticket,
            organization,
            project,
            query,
            language,
            separator,
        )]
    }

    pub(super) fn close_export(&mut self) -> Vec<Command> {
        if let Some(csv) = self.list_page().map(|page| &mut page.list.csv)
            && csv
                .export
                .as_ref()
                .is_some_and(|dialog| !dialog.is_sending())
        {
            csv.export = None;
        }
        Vec::new()
    }

    pub(super) fn exported(
        &mut self,
        ticket: Ticket,
        answer: Result<FileContent, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let Some(dialog) = &mut page.list.csv.export else {
            return Vec::new();
        };
        let Some((_, query, language, separator)) =
            dialog.sending.take_if(|sending| sending.0 == ticket)
        else {
            return Vec::new();
        };
        let error = match answer {
            Ok(content) => {
                page.list.csv.export = None;
                return vec![Command::SaveExport {
                    name: format!("{}.csv", page.project.key),
                    content,
                    organization,
                    project: page.project.id.clone(),
                    query,
                    language,
                    separator,
                }];
            }
            Err(error) => error,
        };
        dialog.error = Some(match (error.code(), QueryError::of(&error)) {
            (Some("too_many_requests"), _) => ExportError::TooFast,
            (_, Some(wrong)) => ExportError::Query(wrong),
            _ => ExportError::Failed(error.failure()),
        });
        match error.code() {
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Some("not_allowed") => self.refresh_project(),
            _ => Vec::new(),
        }
    }

    pub(super) fn open_import(&mut self) -> Vec<Command> {
        if let Some(page) = self.page_for_csv()
            && page.imports_data()
        {
            page.list.csv.import = Some(ImportDialog::default());
        }
        Vec::new()
    }

    pub(super) fn close_import(&mut self) -> Vec<Command> {
        if let Some(csv) = self.list_page().map(|page| &mut page.list.csv)
            && csv
                .import
                .as_ref()
                .is_some_and(|dialog| !dialog.is_sending())
        {
            csv.import = None;
        }
        Vec::new()
    }

    /// The dialog of an import, while nothing of it is being created.
    fn import_dialog(&mut self) -> Option<&mut ImportDialog> {
        self.list_page()?
            .list
            .csv
            .import
            .as_mut()
            .filter(|dialog| !dialog.is_sending())
    }

    /// The dialog waiting for a file.
    fn choosing_dialog(&mut self) -> Option<&mut ImportDialog> {
        self.import_dialog()
            .filter(|dialog| dialog.step() == ImportStep::Choose)
    }

    /// One that is too big is not sent; any other is looked at once chosen.
    pub(super) fn choose_import_file(
        &mut self,
        name: String,
        content: FileContent,
    ) -> Vec<Command> {
        let Some(dialog) = self.choosing_dialog() else {
            return Vec::new();
        };
        if content.size() > MAX_IMPORT_BYTES {
            dialog.error = Some(ImportError::TooLarge);
            return Vec::new();
        }
        *dialog = ImportDialog {
            file: Some((name, content)),
            ..ImportDialog::default()
        };
        self.look()
    }

    pub(super) fn refuse_import_file(&mut self, error: ImportError) -> Vec<Command> {
        if let Some(dialog) = self.choosing_dialog() {
            dialog.error = Some(error);
        }
        Vec::new()
    }

    pub(super) fn choose_another_file(&mut self) -> Vec<Command> {
        if let Some(dialog) = self.import_dialog()
            && dialog.step() == ImportStep::Review
        {
            *dialog = ImportDialog::default();
        }
        Vec::new()
    }

    pub(super) fn toggle_create_statuses(&mut self) -> Vec<Command> {
        let Some(dialog) = self.import_dialog() else {
            return Vec::new();
        };
        if dialog.step() != ImportStep::Review || dialog.statuses_offered().is_none() {
            return Vec::new();
        }
        dialog.create_statuses = !dialog.create_statuses;
        self.look()
    }

    pub(super) fn retry_look(&mut self) -> Vec<Command> {
        if self
            .import_dialog()
            .is_none_or(|dialog| !dialog.can_look_again())
        {
            return Vec::new();
        }
        self.look()
    }

    /// Looks at the file chosen: any older look no longer counts.
    fn look(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(dialog) = &mut page.list.csv.import else {
            return Vec::new();
        };
        let Some((_, content)) = &dialog.file else {
            return Vec::new();
        };
        let content = content.clone();
        dialog.error = None;
        dialog.looking = Some(ticket);
        vec![Command::PreviewImport(
            ticket,
            organization,
            project,
            content,
            dialog.create_statuses,
        )]
    }

    pub(super) fn import_looked(
        &mut self,
        ticket: Ticket,
        answer: Result<ImportPreview, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(dialog) = self
            .project_page_mut()
            .and_then(|page| page.list.csv.import.as_mut())
            .filter(|dialog| dialog.looking == Some(ticket))
        else {
            return Vec::new();
        };
        dialog.looking = None;
        let error = match answer {
            Ok(preview) => {
                // The role changed: they can no longer be created.
                let again = dialog.create_statuses && !preview.can_create_statuses;
                dialog.create_statuses &= preview.can_create_statuses;
                dialog.preview = Some(preview);
                return if again { self.look() } else { Vec::new() };
            }
            Err(error) => error,
        };
        dialog.preview = None;
        dialog.error = Some(import_error(&error));
        match error.code() {
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Some("not_allowed") => self.refresh_project(),
            _ => Vec::new(),
        }
    }

    /// Creates the issues of the file: once, and never again by itself.
    pub(super) fn confirm_import(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.list_page() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let Some(dialog) = &mut page.list.csv.import else {
            return Vec::new();
        };
        if !dialog.can_import() {
            return Vec::new();
        }
        let Some((_, content)) = &dialog.file else {
            return Vec::new();
        };
        let content = content.clone();
        let create = dialog.create_statuses;
        let new_statuses = create
            && dialog
                .preview
                .as_ref()
                .is_some_and(|preview| !preview.missing_statuses.is_empty());
        dialog.error = None;
        dialog.sending = Some(ticket);
        self.sent_imports
            .retain(|(sent, ..)| sent.0 > self.session_began);
        self.sent_imports
            .push((ticket, project.clone(), new_statuses));
        vec![Command::ImportIssues(
            ticket,
            organization,
            project,
            content,
            create,
        )]
    }

    pub(super) fn imported(
        &mut self,
        ticket: Ticket,
        answer: Result<ImportReport, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(index) = self.sent_imports.iter().position(|sent| sent.0 == ticket) else {
            return Vec::new();
        };
        let (_, project, new_statuses) = self.sent_imports.remove(index);
        let changed = answer.as_ref().err().is_none_or(may_be_done);
        // Only the page that sent it says how it ended; one opened since
        // may still show the issues as they were.
        let dialog = self
            .project_page_mut()
            .and_then(|page| page.list.csv.import.as_mut())
            .filter(|dialog| dialog.sending == Some(ticket));
        let Some(dialog) = dialog else {
            return if changed {
                self.read_imported(&project, ticket, new_statuses)
            } else {
                Vec::new()
            };
        };
        dialog.sending = None;
        match &answer {
            Ok(report) => dialog.outcome = Some(ImportOutcome::of(report)),
            Err(error) if changed => {
                dialog.outcome = Some(ImportOutcome::Unsure(error.failure()));
            }
            Err(error) => {
                dialog.error = Some(import_error(error));
                return match error.code() {
                    Some("project_not_found") => {
                        self.screen = Screen::Project(ProjectView::NotFound);
                        Vec::new()
                    }
                    Some("not_allowed") => self.refresh_project(),
                    _ => Vec::new(),
                };
            }
        }
        self.read_imported(&project, ticket, new_statuses)
    }

    /// Reads again what an import may have changed, if `project` is open.
    /// The query runs again when the issues arrive.
    fn read_imported(
        &mut self,
        project: &ProjectId,
        ticket: Ticket,
        new_statuses: bool,
    ) -> Vec<Command> {
        let open = self
            .project_page_mut()
            .is_some_and(|page| page.project.id == *project);
        if !open || ticket.0 <= self.session_began {
            return Vec::new();
        }
        let mut commands = if new_statuses {
            self.load_workflow()
        } else {
            Vec::new()
        };
        commands.extend(self.load_issues());
        commands.extend(self.reload_open_history());
        commands
    }
}
