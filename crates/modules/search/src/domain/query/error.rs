//! Why a text is not a query, and why a query could not be run.

use super::Field;

/// What is wrong with the text of a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryProblem {
    /// More than [`super::MAX_QUERY_CHARS`] characters.
    TooLong,
    /// A word or a sign where another was expected, or the text ended.
    Unexpected,
    /// A quoted text without its closing quote.
    UnclosedText,
    UnknownField,
    UnknownFunction,
    /// A type, a status group or a priority that is none.
    UnknownWord,
    /// The field does not admit that operator, or does not sort.
    OperatorNotAllowed,
    /// Not a number or a date, or a function on a field it is not for.
    InvalidValue,
    /// Too many tests, listed values, nested parentheses or sorts.
    TooComplex,
}

/// A text that is not a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError {
    pub problem: QueryProblem,
    /// Where it is, in characters of the text (not bytes).
    pub at: usize,
    /// The offending word or sign, where there is one.
    pub term: Option<String>,
}

impl QueryError {
    /// `at` is the first character of the typed text that does not fit.
    pub(super) fn too_long(at: usize) -> Self {
        Self {
            problem: QueryProblem::TooLong,
            at,
            term: None,
        }
    }
}

/// A name the project does not have. It is found when the query is run and
/// not when it is parsed: a saved query must survive renaming a sprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownValue {
    pub field: Field,
    pub term: String,
}
