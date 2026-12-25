//! The issues of a query as a CSV file.

use crate::domain::{IssueId, Language, Searchable};

/// The issues, in that order, with every field and the headers and words of
/// a language.
pub fn export_csv(_searchable: &Searchable, _issues: &[IssueId], _language: Language) -> String {
    String::new()
}
