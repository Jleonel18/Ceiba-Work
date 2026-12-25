//! Exporting and importing CSV from the list (E8-5).

use super::{App, Command, Ticket};
use crate::gateway::{FileContent, GatewayError, ImportPreview, ImportReport, Separator};
use crate::screens::csv::ImportError;

impl App {
    pub(super) fn open_export(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn choose_separator(&mut self, _separator: Separator) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn confirm_export(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn close_export(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn exported(
        &mut self,
        _ticket: Ticket,
        _answer: Result<FileContent, GatewayError>,
    ) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn open_import(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn close_import(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn choose_import_file(
        &mut self,
        _name: String,
        _content: FileContent,
    ) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn refuse_import_file(&mut self, _error: ImportError) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn choose_another_file(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn toggle_create_statuses(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn retry_look(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn confirm_import(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn import_looked(
        &mut self,
        _ticket: Ticket,
        _answer: Result<ImportPreview, GatewayError>,
    ) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn imported(
        &mut self,
        _ticket: Ticket,
        _answer: Result<ImportReport, GatewayError>,
    ) -> Vec<Command> {
        Vec::new()
    }
}
