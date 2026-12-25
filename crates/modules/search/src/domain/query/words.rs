//! The words of the language that are not fields: the keywords, the
//! functions and the values of the closed lists.

use super::fold::{fold, is_accent_mark};
use crate::domain::{IssueType, Language, Priority, StatusGroup};

/// A value of a closed list with its canonical word in each language.
pub(super) type Words<T> = [(T, &'static str, &'static str)];

pub(super) const TYPES: &Words<IssueType> = &[
    (IssueType::Epic, "epic", "épica"),
    (IssueType::Story, "story", "historia"),
    (IssueType::Task, "task", "tarea"),
    (IssueType::Bug, "bug", "error"),
    (IssueType::Subtask, "subtask", "subtarea"),
];

pub(super) const GROUPS: &Words<StatusGroup> = &[
    (StatusGroup::ToDo, "todo", "por_hacer"),
    (StatusGroup::InProgress, "in_progress", "en_curso"),
    (StatusGroup::Done, "done", "hecho"),
];

/// As the interface calls them.
pub(super) const PRIORITIES: &Words<Priority> = &[
    (Priority::Lowest, "lowest", "más_baja"),
    (Priority::Low, "low", "baja"),
    (Priority::Medium, "medium", "media"),
    (Priority::High, "high", "alta"),
    (Priority::Highest, "highest", "más_alta"),
];

/// Words that are only values when quoted.
const RESERVED: &[&str] = &[
    "and", "or", "not", "in", "is", "empty", "order", "by", "asc", "desc", "y", "o", "no", "en",
    "esta", "vacio", "ordenar", "por",
];

pub(super) fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&fold(word).as_str())
}

/// The characters of a word written without quotes.
pub(super) fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || "_-.".contains(character) || is_accent_mark(character)
}

/// The value a word of either language names; a space may stand for `_`, as
/// in "por hacer".
pub(super) fn value_named<T: Copy>(words: &Words<T>, word: &str) -> Option<T> {
    let word = fold(word).replace(' ', "_");
    words
        .iter()
        .find(|(_, english, spanish)| word == *english || word == fold(spanish))
        .map(|(value, _, _)| *value)
}

pub(super) fn word_of<T: PartialEq>(
    words: &Words<T>,
    value: &T,
    language: Language,
) -> &'static str {
    words
        .iter()
        .find(|(listed, _, _)| listed == value)
        .map_or("", |(_, english, spanish)| match language {
            Language::English => english,
            Language::Spanish => spanish,
        })
}
