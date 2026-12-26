//! Exporting and importing CSV from the list of a project (E8-5): the two
//! dialogs and what each answer says. The interface never reads the file:
//! the system does.

use crate::Language;
use crate::app::Ticket;
use crate::gateway::{
    Failure, FileContent, ImportFailure, ImportPreview, ImportProblem, ImportReport, Separator,
};
use crate::screens::board::IssueEditError;
use crate::screens::list::QueryError;

/// Why an export did not bring a file, said in its dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// `too_many_requests` (D51).
    TooFast,
    /// The query on screen is no longer one the system takes.
    Query(QueryError),
    Failed(Failure),
}

/// The dialog of «Exportar».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportDialog {
    /// The request on its way, with the query it asked for.
    pub(crate) sending: Option<(Ticket, String, Language, Separator)>,
    pub(crate) error: Option<ExportError>,
}

impl ExportDialog {
    pub fn is_sending(&self) -> bool {
        self.sending.is_some()
    }

    pub fn error(&self) -> Option<&ExportError> {
        self.error.as_ref()
    }
}

/// Why there is no file to import, or it could not be looked at or sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError {
    /// Over `MAX_IMPORT_BYTES`, or `payload_too_large`.
    TooLarge,
    /// The browser could not read it.
    Unreadable,
    /// `csv_empty`.
    Empty,
    /// `csv_unreadable`.
    NotCsv,
    /// `csv_no_title_column`.
    NoTitleColumn,
    /// `csv_too_many_rows`.
    TooManyRows,
    /// `too_many_requests` (D51).
    TooFast,
    Failed(Failure),
}

/// Why a row was not created, or only in part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowReason {
    /// One the panel of an issue says about its form.
    Edit(IssueEditError),
    DescriptionTooLong,
    InvalidCharacter,
    InvalidLabels,
    ParentNotFound,
    ParentNotAllowed,
    ParentCycle,
    ParentFailed,
    InvalidStatus,
    NotAllowed,
    ChangedMeanwhile,
    Other,
}

impl RowReason {
    pub(crate) fn of(code: &str) -> Self {
        use IssueEditError as Edit;
        match code {
            "issue_title_missing" => Self::Edit(Edit::TitleMissing),
            "issue_title_too_long" => Self::Edit(Edit::TitleTooLong),
            "issue_description_too_long" => Self::DescriptionTooLong,
            "invalid_character" => Self::InvalidCharacter,
            "invalid_points" => Self::Edit(Edit::PointsInvalid),
            "epic_with_points" => Self::Edit(Edit::EpicWithPoints),
            "invalid_date" => Self::Edit(Edit::InvalidDate),
            "start_after_due" => Self::Edit(Edit::StartAfterDue),
            "invalid_labels" => Self::InvalidLabels,
            "subtask_without_parent" => Self::Edit(Edit::ParentMissing),
            "parent_not_found" => Self::ParentNotFound,
            "parent_not_allowed" => Self::ParentNotAllowed,
            "parent_cycle" => Self::ParentCycle,
            "parent_failed" => Self::ParentFailed,
            "invalid_status" => Self::InvalidStatus,
            "assignee_not_allowed" => Self::Edit(Edit::AssigneeNotAllowed),
            "not_allowed" => Self::NotAllowed,
            "changed_meanwhile" => Self::ChangedMeanwhile,
            _ => Self::Other,
        }
    }
}

/// A row of the file and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowSaid {
    pub row: u32,
    pub reason: RowReason,
}

impl RowSaid {
    fn problem(problem: &ImportProblem) -> Self {
        Self {
            row: problem.row,
            reason: RowReason::of(&problem.code),
        }
    }

    fn failure(failure: &ImportFailure) -> Self {
        Self {
            row: failure.row,
            reason: RowReason::of(&failure.code),
        }
    }
}

/// How an import ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportOutcome {
    Done {
        created: u32,
        refused: Vec<RowSaid>,
        /// Created, but a later step of the row was refused.
        partial: Vec<RowSaid>,
    },
    /// No answer, or the system failed halfway: some may have been created.
    Unsure(Failure),
}

impl ImportOutcome {
    pub(crate) fn of(report: &ImportReport) -> Self {
        let rows = |created: bool| {
            report
                .failed
                .iter()
                .filter(|failure| failure.created == created)
                .map(RowSaid::failure)
                .collect()
        };
        Self::Done {
            created: report.created,
            refused: rows(false),
            partial: rows(true),
        }
    }
}

/// The step the dialog of «Importar» is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStep {
    Choose,
    Review,
    Result,
}

/// The dialog of «Importar».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportDialog {
    /// The file chosen and its name.
    pub(crate) file: Option<(String, FileContent)>,
    pub(crate) create_statuses: bool,
    /// The last look asked for: only its answer counts.
    pub(crate) looking: Option<Ticket>,
    pub(crate) preview: Option<ImportPreview>,
    pub(crate) sending: Option<Ticket>,
    pub(crate) outcome: Option<ImportOutcome>,
    pub(crate) error: Option<ImportError>,
}

impl ImportDialog {
    pub fn step(&self) -> ImportStep {
        if self.outcome.is_some() {
            ImportStep::Result
        } else if self.file.is_some() {
            ImportStep::Review
        } else {
            ImportStep::Choose
        }
    }

    pub fn file_name(&self) -> Option<&str> {
        self.file.as_ref().map(|(name, _)| name.as_str())
    }

    pub fn is_looking(&self) -> bool {
        self.looking.is_some()
    }

    pub fn is_sending(&self) -> bool {
        self.sending.is_some()
    }

    /// What the file would do, as last looked at.
    pub fn preview(&self) -> Option<&ImportPreview> {
        self.preview.as_ref()
    }

    /// The rows that would not be created.
    pub fn problems(&self) -> Vec<RowSaid> {
        self.preview
            .iter()
            .flat_map(|preview| &preview.problems)
            .map(RowSaid::problem)
            .collect()
    }

    /// Whether «Crear los estados que faltan» is offered, and if it is
    /// ticked.
    pub fn statuses_offered(&self) -> Option<bool> {
        let preview = self.preview.as_ref()?;
        (preview.can_create_statuses
            && (self.create_statuses || !preview.missing_statuses.is_empty()))
        .then_some(self.create_statuses)
    }

    /// Whether «Crear N tareas» would send.
    pub fn can_import(&self) -> bool {
        self.outcome.is_none()
            && self.looking.is_none()
            && self.sending.is_none()
            && self
                .preview
                .as_ref()
                .is_some_and(|preview| preview.ready > 0)
    }

    /// Whether looking again may help: nothing is wrong with the file.
    pub fn can_look_again(&self) -> bool {
        self.file.is_some()
            && self.outcome.is_none()
            && self.looking.is_none()
            && self.preview.is_none()
            && matches!(
                self.error,
                Some(ImportError::TooFast | ImportError::Failed(_))
            )
    }

    pub fn outcome(&self) -> Option<&ImportOutcome> {
        self.outcome.as_ref()
    }

    pub fn error(&self) -> Option<ImportError> {
        self.error
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Csv {
    /// The separator the person chose, while the page is open.
    pub(crate) separator: Option<Separator>,
    pub(crate) export: Option<ExportDialog>,
    pub(crate) import: Option<ImportDialog>,
}

impl Csv {
    /// The one chosen, or else what a spreadsheet expects in `language`.
    pub fn separator(&self, language: Language) -> Separator {
        self.separator.unwrap_or(match language {
            Language::Spanish => Separator::Semicolon,
            Language::English => Separator::Comma,
        })
    }

    pub fn export(&self) -> Option<&ExportDialog> {
        self.export.as_ref()
    }

    pub fn import(&self) -> Option<&ImportDialog> {
        self.import.as_ref()
    }

    /// The tab is left: an import on its way, or how it ended, stays; the
    /// rest is forgotten.
    pub(crate) fn leave(&mut self) {
        self.export = None;
        if self
            .import
            .as_ref()
            .is_some_and(|import| import.sending.is_none() && import.outcome.is_none())
        {
            self.import = None;
        }
    }
}
