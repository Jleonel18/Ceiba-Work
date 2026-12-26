//! The issues of a query as a CSV file.

use std::collections::HashMap;

use time::Date;

use super::codec::{self, Separator};
use super::columns::Column;
use crate::domain::query::{priority_word, type_word};
use crate::domain::{IssueId, Language, Searchable, SearchedIssue, SearchedPerson, StatusGroup};

/// The issues, in that order, with every field and the headers and words of
/// a language.
pub fn export_csv(
    searchable: &Searchable,
    issues: &[IssueId],
    language: Language,
    separator: Separator,
) -> String {
    let by_id: HashMap<IssueId, &SearchedIssue> = searchable
        .issues
        .iter()
        .map(|issue| (issue.id, issue))
        .collect();
    let groups: HashMap<&str, StatusGroup> = searchable
        .statuses
        .iter()
        .map(|status| (status.name.as_str(), status.group))
        .collect();
    let rows: Vec<Vec<String>> = issues
        .iter()
        .filter_map(|id| by_id.get(id))
        .map(|issue| {
            let group = groups.get(issue.status.as_str()).copied();
            Column::exported(language)
                .map(|(column, _)| cell(issue, column, group, language))
                .collect()
        })
        .collect();
    let header = Column::exported(language)
        .map(|(_, header)| header)
        .collect();
    let rows = rows
        .iter()
        .map(|row| row.iter().map(String::as_str).collect());
    codec::write(std::iter::once(header).chain(rows), separator)
}

fn cell(
    issue: &SearchedIssue,
    column: Column,
    group: Option<StatusGroup>,
    language: Language,
) -> String {
    let name = |person: &SearchedPerson| person.name.clone().unwrap_or_default();
    let day = |date: Option<Date>| date.map(written_day).unwrap_or_default();
    match column {
        Column::Key => issue.key.clone(),
        Column::Id => String::new(),
        Column::Type => as_read(type_word(issue.issue_type, language)),
        Column::Title => issue.title.clone(),
        Column::Description => issue.description.clone().unwrap_or_default(),
        Column::Status => issue.status.clone(),
        Column::Group => group
            .map(|group| group_word(group, language).to_owned())
            .unwrap_or_default(),
        Column::Assignee => issue.assignee.as_ref().map(name).unwrap_or_default(),
        Column::Reporter => name(&issue.reporter),
        Column::Priority => issue
            .priority
            .map(|priority| as_read(priority_word(priority, language)))
            .unwrap_or_default(),
        Column::Points => issue
            .points
            .map(|points| points.to_string())
            .unwrap_or_default(),
        Column::Labels => issue.labels.join(", "),
        Column::Sprint => issue
            .sprint
            .as_ref()
            .map(|sprint| sprint.name.clone())
            .unwrap_or_default(),
        Column::Version => issue.version.clone().unwrap_or_default(),
        Column::Parent => issue.parent.clone().unwrap_or_default(),
        Column::Start => day(issue.start),
        Column::Due => day(issue.due),
        Column::Created => issue.created.to_string(),
        Column::Updated => issue.updated.to_string(),
    }
}

/// A word of the query language as a person reads it: «Más alta».
fn as_read(word: &str) -> String {
    let mut characters = word.chars();
    characters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(characters.map(|character| if character == '_' { ' ' } else { character }))
        .collect()
}

/// As the interface calls the groups; the words of the query are not.
fn group_word(group: StatusGroup, language: Language) -> &'static str {
    match (group, language) {
        (StatusGroup::ToDo, Language::English) => "To do",
        (StatusGroup::ToDo, Language::Spanish) => "Por hacer",
        (StatusGroup::InProgress, Language::English) => "In progress",
        (StatusGroup::InProgress, Language::Spanish) => "En curso",
        (StatusGroup::Done, Language::English) => "Done",
        (StatusGroup::Done, Language::Spanish) => "Hecho",
    }
}

fn written_day(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}
