//! The tab «Lista» of a project (E8-1 to E8-3): the query being typed, what
//! the last one found, the columns shown and the saved filters. The
//! interface never reads a query: the system does.

use crate::app::Ticket;
use crate::gateway::{AccountId, Column, Failure, GatewayError, IssueId, SavedFilter};
use crate::screens::account::Loadable;
use crate::screens::bulk::Bulk;
use crate::screens::csv::Csv;

/// How many rows are drawn at first, and how many more each «Mostrar más».
pub const PAGE_ROWS: usize = 100;

/// What is wrong in a query, from its code (E8-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryErrorKind {
    TooLong,
    Unexpected,
    UnclosedText,
    UnknownField,
    UnknownFunction,
    UnknownWord,
    OperatorNotAllowed,
    InvalidValue,
    TooComplex,
    /// A name the project does not have.
    UnknownValue,
}

/// A query the system refused: what is wrong and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError {
    pub(crate) kind: QueryErrorKind,
    pub(crate) position: Option<u32>,
    pub(crate) term: Option<String>,
}

impl QueryError {
    pub(crate) fn of(error: &GatewayError) -> Option<Self> {
        let GatewayError::Code {
            code,
            position,
            term,
            ..
        } = error
        else {
            return None;
        };
        let kind = match code.as_str() {
            "query_too_long" => QueryErrorKind::TooLong,
            "query_unexpected" => QueryErrorKind::Unexpected,
            "query_unclosed_text" => QueryErrorKind::UnclosedText,
            "query_unknown_field" => QueryErrorKind::UnknownField,
            "query_unknown_function" => QueryErrorKind::UnknownFunction,
            "query_unknown_word" => QueryErrorKind::UnknownWord,
            "query_operator_not_allowed" => QueryErrorKind::OperatorNotAllowed,
            "query_invalid_value" => QueryErrorKind::InvalidValue,
            "query_too_complex" => QueryErrorKind::TooComplex,
            "query_unknown_value" => QueryErrorKind::UnknownValue,
            _ => return None,
        };
        Some(Self {
            kind,
            position: *position,
            term: term.clone(),
        })
    }

    pub fn kind(&self) -> QueryErrorKind {
        self.kind
    }

    /// The character where it is wrong, counted from 1, as people do.
    pub fn character(&self) -> Option<u32> {
        self.position.map(|position| position.saturating_add(1))
    }

    pub fn term(&self) -> Option<&str> {
        self.term.as_deref()
    }
}

/// What the last search answered instead of a result. The result shown
/// stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchNotice {
    Query(QueryError),
    /// No answer; it can be retried.
    Unreachable,
    Failed(Failure),
}

/// A search on its way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Running {
    pub(crate) ticket: Ticket,
    /// The query sent.
    pub(crate) query: String,
    /// What the field held when it was sent, if the answer may replace it.
    pub(crate) field: Option<String>,
}

/// The dialog that saves a new filter, or renames or shares one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterForm {
    /// The filter renamed or shared; none saves a new one.
    pub(crate) editing: Option<String>,
    pub(crate) name: String,
    pub(crate) shared: bool,
    pub(crate) error: Option<FilterFormError>,
}

/// What is wrong in the dialog of a filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterFormError {
    NameMissing,
    NameTooLong,
    NameInvalidCharacter,
    TooMany,
    /// `changed_meanwhile`: the filters were read again; what was typed is
    /// kept and may be saved over the new revision.
    ChangedMeanwhile,
    /// The query to be saved is wrong.
    Query(QueryError),
}

impl FilterFormError {
    pub(crate) fn of(error: &GatewayError) -> Option<Self> {
        match error.code() {
            Some("filter_name_missing") => Some(Self::NameMissing),
            Some("filter_name_too_long") => Some(Self::NameTooLong),
            Some("filter_name_invalid_character") => Some(Self::NameInvalidCharacter),
            Some("too_many_filters") => Some(Self::TooMany),
            _ => QueryError::of(error).map(Self::Query),
        }
    }
}

impl FilterForm {
    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn shared(&self) -> bool {
        self.shared
    }

    pub fn error(&self) -> Option<&FilterFormError> {
        self.error.as_ref()
    }
}

/// What an answer about the saved filters says, above the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterNotice {
    /// `changed_meanwhile`: they were read again.
    ChangedMeanwhile,
    /// `filter_not_found`: it was taken off the list.
    Gone,
    /// `too_many_filters`.
    TooMany,
    /// No answer: it may have been saved, and it is not sent again.
    Unreachable,
    Failed(Failure),
}

/// A write of a filter on its way: one at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Writing {
    pub(crate) ticket: Ticket,
    /// The filter saved over, or being deleted.
    pub(crate) filter: Option<String>,
    /// What the field held, if the query in it is what is saved: that query
    /// runs once it is stored.
    pub(crate) field: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListTab {
    /// The query in the field.
    pub(crate) typed: String,
    /// The query of the result on screen, as the system wrote it.
    pub(crate) current: String,
    pub(crate) running: Option<Running>,
    /// The issues found, in order; none until the first answer.
    pub(crate) result: Option<Vec<IssueId>>,
    /// Why the last search of `notice_query` has no result of its own.
    pub(crate) notice: Option<SearchNotice>,
    pub(crate) notice_query: String,
    /// How many rows are drawn.
    pub(crate) rows: usize,
    pub(crate) columns: Vec<Column>,
    pub(crate) choosing_columns: bool,
    /// The issues of the page as the search saw them: a change runs it again.
    pub(crate) seen: Option<Vec<(IssueId, u64, String)>>,
    /// The result has not been compared with the issues of the page yet.
    pub(crate) unchecked: bool,
    /// The identifiers not on the page that were already asked for.
    pub(crate) asked: Vec<IssueId>,
    pub(crate) filters: Loadable<Vec<SavedFilter>>,
    pub(crate) filters_loading: Option<Ticket>,
    /// The filter chosen in the list.
    pub(crate) chosen: Option<String>,
    pub(crate) form: Option<FilterForm>,
    /// The filter whose deletion waits for a confirmation.
    pub(crate) removing: Option<String>,
    pub(crate) writing: Option<Writing>,
    pub(crate) filter_notice: Option<FilterNotice>,
    pub(crate) bulk: Bulk,
    pub(crate) csv: Csv,
}

impl Default for ListTab {
    fn default() -> Self {
        Self {
            typed: String::new(),
            current: String::new(),
            running: None,
            result: None,
            notice: None,
            notice_query: String::new(),
            rows: PAGE_ROWS,
            columns: Column::DEFAULT.to_vec(),
            choosing_columns: false,
            seen: None,
            unchecked: false,
            asked: Vec::new(),
            filters: Loadable::Loading,
            filters_loading: None,
            chosen: None,
            form: None,
            removing: None,
            writing: None,
            filter_notice: None,
            bulk: Bulk::default(),
            csv: Csv::default(),
        }
    }
}

impl ListTab {
    pub fn query(&self) -> &str {
        &self.typed
    }

    /// The selection and what is being done with it (E8-4).
    pub fn bulk(&self) -> &Bulk {
        &self.bulk
    }

    /// Exporting and importing (E8-5).
    pub fn csv(&self) -> &Csv {
        &self.csv
    }

    /// Whether a search is on its way.
    pub fn is_searching(&self) -> bool {
        self.running.is_some()
    }

    /// The issues found, in order; none until the first answer.
    pub fn result(&self) -> Option<&[IssueId]> {
        self.result.as_deref()
    }

    pub fn notice(&self) -> Option<&SearchNotice> {
        self.notice.as_ref()
    }

    /// How many rows may be drawn now.
    pub fn row_limit(&self) -> usize {
        self.rows
    }

    pub fn has_more(&self) -> bool {
        self.result
            .as_ref()
            .is_some_and(|ids| ids.len() > self.rows)
    }

    /// The columns shown, in order.
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn is_choosing_columns(&self) -> bool {
        self.choosing_columns
    }

    /// Every column, those shown first and in their order.
    pub fn column_choices(&self) -> Vec<(Column, bool)> {
        let shown = self.columns.iter().map(|column| (*column, true));
        let hidden = Column::ALL
            .into_iter()
            .filter(|column| !self.columns.contains(column))
            .map(|column| (column, false));
        shown.chain(hidden).collect()
    }

    pub fn filters(&self) -> &Loadable<Vec<SavedFilter>> {
        &self.filters
    }

    /// The filter chosen in the list, while it is in it.
    pub fn chosen(&self) -> Option<&SavedFilter> {
        self.filter(self.chosen.as_deref()?)
    }

    pub(crate) fn filter(&self, id: &str) -> Option<&SavedFilter> {
        self.filters.loaded()?.iter().find(|filter| filter.id == id)
    }

    /// Whether the filter chosen is that account's: only its owner changes
    /// it.
    pub fn owns_chosen(&self, account: &AccountId) -> bool {
        self.chosen().is_some_and(|filter| filter.owner == *account)
    }

    /// Whether that account may delete the filter chosen: its owner, and for
    /// a shared one also whoever configures the project.
    pub fn may_delete_chosen(&self, account: &AccountId, configures: bool) -> bool {
        self.chosen()
            .is_some_and(|filter| filter.owner == *account || (filter.shared && configures))
    }

    /// Whether the query or the columns differ from the filter chosen.
    pub fn differs_from_chosen(&self) -> bool {
        self.chosen().is_some_and(|filter| {
            self.typed.trim() != filter.query || self.columns != filter.columns
        })
    }

    pub fn form(&self) -> Option<&FilterForm> {
        self.form.as_ref()
    }

    /// The filter whose deletion waits for a confirmation.
    pub fn removing(&self) -> Option<&SavedFilter> {
        self.filter(self.removing.as_deref()?)
    }

    /// Whether a write of a filter is on its way.
    pub fn is_writing(&self) -> bool {
        self.writing.is_some()
    }

    pub fn filter_notice(&self) -> Option<&FilterNotice> {
        self.filter_notice.as_ref()
    }
}
