//! The query language of the issues of a project (E8-1): a condition and an
//! order, written in Spanish or English.

mod error;
mod evaluate;
mod field;
mod fold;
mod lexer;
mod parser;
#[cfg(test)]
mod tests;
mod tree;
mod words;
mod writer;

pub use error::{QueryError, QueryProblem, UnknownValue};
pub use field::Field;

use crate::domain::{AccountId, IssueId, IssueType, Language, Priority, Searchable};
use time::Date;
use tree::{Condition, Sort};

/// How many characters a query may have.
pub const MAX_QUERY_CHARS: usize = 2000;
/// How many tests a query may make.
pub const MAX_TESTS: usize = 100;
/// How many values all the `IN` of a query may list together.
pub const MAX_IN_VALUES: usize = 100;
/// How deep parentheses may nest.
pub const MAX_NESTING: usize = 20;
/// How many fields a query may sort by.
pub const MAX_SORTS: usize = 5;

/// A query, built only by parsing it, so its limits always hold. The
/// default one is every issue by number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// `None` is every issue.
    condition: Option<Condition>,
    /// Without any, by number.
    sorts: Vec<Sort>,
}

impl Query {
    /// Reads a query, with the words of either language.
    pub fn parse(text: &str) -> Result<Self, QueryError> {
        let (condition, sorts) = parser::parse(text)?;
        let query = Self { condition, sorts };
        // What is stored and shown is the written query, which can be longer
        // than what was typed: it has to be readable too.
        let too_long = [Language::English, Language::Spanish]
            .into_iter()
            .any(|language| query.written(language).chars().count() > MAX_QUERY_CHARS);
        if too_long {
            return Err(QueryError::too_long(text.chars().count()));
        }
        Ok(query)
    }

    /// Its canonical text in a language: parsing it gives the same query.
    pub fn written(&self, language: Language) -> String {
        writer::write(self.condition.as_ref(), &self.sorts, language)
    }

    /// The issues it finds, in its order. `today` is the day `today()`
    /// means and `actor` who `currentUser()` is.
    pub fn run(
        &self,
        searchable: &Searchable,
        today: Date,
        actor: AccountId,
    ) -> Result<Vec<IssueId>, UnknownValue> {
        evaluate::run(
            self.condition.as_ref(),
            &self.sorts,
            searchable,
            today,
            actor,
        )
    }
}

/// How texts are compared, for whoever else in the domain compares names.
pub(in crate::domain) fn folded(text: &str) -> String {
    fold::fold(text)
}

/// The type a word of either language names.
pub(in crate::domain) fn type_named(word: &str) -> Option<IssueType> {
    words::value_named(words::TYPES, word)
}

/// The priority a word of either language names.
pub(in crate::domain) fn priority_named(word: &str) -> Option<Priority> {
    words::value_named(words::PRIORITIES, word)
}

/// The canonical word of a type: lower case.
pub(in crate::domain) fn type_word(kind: IssueType, language: Language) -> &'static str {
    words::word_of(words::TYPES, &kind, language)
}

/// The canonical word of a priority: lower case, with `_` for spaces.
pub(in crate::domain) fn priority_word(priority: Priority, language: Language) -> &'static str {
    words::word_of(words::PRIORITIES, &priority, language)
}
