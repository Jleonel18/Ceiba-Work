//! Pure domain of the search module: the query language and what it is run
//! over.
//!
//! No I/O in this layer: no database, HTTP, filesystem or async runtime. A
//! query is run here, over the issues of one project, and not translated to
//! SQL, so both storage engines give the same answer (D87).

mod csv;
mod query;
mod references;
mod searchable;

pub use ceiba_kernel::Language;
pub use csv::{
    ExistingIssue, FileError, ImportContext, ImportFile, ImportLookup, ImportedIssue, ImportedRow,
    IssueToImport, MAX_IMPORT_BYTES, MAX_IMPORT_COLUMNS, MAX_IMPORT_ROWS, Named, NewStatus,
    ParentRef, PlannedIssue, Resolved, RowProblem, Separator, SprintId, StatusId, VersionId,
    distinct_names, distinct_statuses, export_csv, plan_import, read_import,
};
pub use query::{
    Field, MAX_IN_VALUES, MAX_NESTING, MAX_QUERY_CHARS, MAX_SORTS, MAX_TESTS, Query, QueryError,
    QueryProblem, UnknownValue,
};
pub use references::{AccountId, IssueId, OrganizationId, ProjectId};
pub use searchable::{
    IssueType, Priority, Searchable, SearchedIssue, SearchedPerson, SearchedSprint, SearchedStatus,
    StatusGroup,
};
