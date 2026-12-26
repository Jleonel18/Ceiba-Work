//! What the words of a file mean, ours or Jira's, in both languages. Those
//! of the query language count too.

use crate::domain::query::{folded, priority_named, type_named};
use crate::domain::{IssueType, Priority, StatusGroup};

/// The type a word names.
pub(super) fn issue_type(word: &str) -> Option<IssueType> {
    match folded(word).as_str() {
        "historia de usuario" => Some(IssueType::Story),
        "sub-task" | "sub-tarea" => Some(IssueType::Subtask),
        other => type_named(other),
    }
}

/// The priority a word names; the older ones of Jira go to one of the five.
pub(super) fn priority(word: &str) -> Option<Priority> {
    match folded(word).as_str() {
        "blocker" | "bloqueante" | "bloqueador" | "la mas alta" => Some(Priority::Highest),
        "critical" | "critica" | "critico" => Some(Priority::High),
        "major" | "mayor" => Some(Priority::Medium),
        "minor" | "menor" => Some(Priority::Low),
        "trivial" | "la mas baja" => Some(Priority::Lowest),
        other => priority_named(other),
    }
}

/// A whole number, zero or more. Jira writes `3.0`.
pub(super) fn points(text: &str) -> Option<u32> {
    let (whole, fraction) = text.split_once(['.', ',']).unwrap_or((text, "0"));
    let zeros = !fraction.is_empty() && fraction.bytes().all(|byte| byte == b'0');
    let digits = !whole.is_empty() && whole.bytes().all(|byte| byte.is_ascii_digit());
    (zeros && digits).then(|| whole.parse().ok()).flatten()
}

/// The group a status category, or a group of an export, names.
pub(super) fn group_of_category(word: &str) -> Option<StatusGroup> {
    match folded(word).as_str() {
        "to do" | "todo" | "por hacer" | "por_hacer" | "tareas por hacer" | "new" | "nuevo" => {
            Some(StatusGroup::ToDo)
        }
        "in progress" | "in_progress" | "en curso" | "en_curso" | "en progreso" => {
            Some(StatusGroup::InProgress)
        }
        "done" | "hecho" | "listo" | "finalizado" | "completado" => Some(StatusGroup::Done),
        _ => None,
    }
}

/// The group of a status by its name, when the file does not say it: in
/// progress for one nobody knows.
pub(super) fn group_of_status(name: &str) -> StatusGroup {
    match folded(name).as_str() {
        "open"
        | "abierto"
        | "abierta"
        | "backlog"
        | "pendiente"
        | "nueva"
        | "selected for development" => StatusGroup::ToDo,
        "closed" | "cerrado" | "cerrada" | "resolved" | "resuelto" | "resuelta" | "complete"
        | "completed" | "completada" | "finished" | "finalizada" | "terminado" | "terminada"
        | "hecha" => StatusGroup::Done,
        _ => group_of_category(name).unwrap_or(StatusGroup::InProgress),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_types_of_jira_in_both_languages() {
        for (words, kind) in [
            (&["Epic", "Épica"][..], IssueType::Epic),
            (
                &["Story", "Historia", "Historia de usuario"],
                IssueType::Story,
            ),
            (&["Task", "Tarea"], IssueType::Task),
            (&["Bug", "Error"], IssueType::Bug),
            (&["Sub-task", "Subtask", "Subtarea"], IssueType::Subtask),
        ] {
            for word in words {
                assert_eq!(issue_type(word), Some(kind), "{word}");
            }
        }
        assert_eq!(issue_type("Spike"), None);
    }

    #[test]
    fn the_priorities_of_jira_in_both_languages() {
        for (words, level) in [
            (
                &["Highest", "Más alta", "Blocker", "Bloqueante"][..],
                Priority::Highest,
            ),
            (&["High", "Alta", "Critical", "Crítica"], Priority::High),
            (&["Medium", "Media", "Major", "Mayor"], Priority::Medium),
            (&["Low", "Baja", "Minor", "Menor"], Priority::Low),
            (&["Lowest", "Más baja", "Trivial"], Priority::Lowest),
        ] {
            for word in words {
                assert_eq!(priority(word), Some(level), "{word}");
            }
        }
        assert_eq!(priority("Urgent"), None);
    }

    #[test]
    fn points_are_whole_numbers() {
        for (text, expected) in [
            ("0", Some(0)),
            ("3", Some(3)),
            ("3.0", Some(3)),
            ("3,00", Some(3)),
            ("3.5", None),
            ("3.", None),
            (".0", None),
            ("-1", None),
            ("+1", None),
            ("3.0.0", None),
            ("4294967296", None),
        ] {
            assert_eq!(points(text), expected, "{text}");
        }
    }
}
