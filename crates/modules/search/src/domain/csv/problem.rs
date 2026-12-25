//! Why a file, or one of its rows, cannot be imported.

/// How big an imported file may be: 5 MiB.
pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;
/// How many rows it may have, besides the header.
pub const MAX_IMPORT_ROWS: usize = 500;
/// How many columns its header may have: far more than any export has.
pub const MAX_IMPORT_COLUMNS: usize = 1000;

/// How many bytes the description of a row may have: 48 KiB. An issue with
/// more could be created and then never edited, since an edit carries its
/// description in a request of 64 KiB at most.
pub const MAX_IMPORTED_DESCRIPTION: usize = 48 * 1024;

/// Why nothing of a file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    /// More than [`MAX_IMPORT_BYTES`].
    TooLarge,
    /// Nothing at all, or only blank lines.
    Empty,
    /// Not UTF-8, a quote that never closes or more than
    /// [`MAX_IMPORT_COLUMNS`] columns.
    Unreadable,
    /// No column says what the title of the issues is.
    NoTitleColumn,
    /// More than [`MAX_IMPORT_ROWS`].
    TooManyRows,
}

/// Why a row was not created, or was created without all it asked for. A
/// closed list, never a text: whoever shows it translates it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowProblem {
    TitleMissing,
    TitleTooLong,
    /// More than [`MAX_IMPORTED_DESCRIPTION`].
    DescriptionTooLong,
    /// A character that cannot be stored, such as NUL.
    InvalidCharacter,
    /// Not a whole number, zero or more.
    InvalidPoints,
    /// The type has no points.
    PointsNotAllowed,
    InvalidDate,
    StartAfterDue,
    /// Too many labels, or one that is too long or not allowed.
    InvalidLabels,
    /// A subtask without a parent.
    ParentMissing,
    /// The parent is neither in the file nor in the project.
    ParentNotFound,
    /// The type does not admit that parent.
    ParentNotAllowed,
    /// Its parents lead back to itself.
    ParentCycle,
    /// The row of its parent was not created.
    ParentFailed,
    /// No status can be called that, or the workflow does not take it.
    InvalidStatus,
    /// The assignee may no longer be given issues.
    AssigneeNotAllowed,
    /// The actor may no longer write in the project.
    NotAllowed,
    /// What it refers to changed while it was imported.
    ChangedMeanwhile,
    /// Any other rule of the issues.
    Refused,
}
