//! Writes a query in a language, in its only canonical form: the canonical
//! words, the fewest parentheses and quotes only where they are needed.

use super::tree::{Check, Condition, Offset, Sort, Test, Value};
use super::words::{self, GROUPS, PRIORITIES, TYPES};
use crate::domain::Language;

struct Keywords {
    and: &'static str,
    or: &'static str,
    not: &'static str,
    is_in: &'static str,
    not_in: &'static str,
    empty: &'static str,
    not_empty: &'static str,
    order_by: &'static str,
    current_user: &'static str,
    active_sprint: &'static str,
    today: &'static str,
    weeks: char,
}

const ENGLISH: Keywords = Keywords {
    and: " AND ",
    or: " OR ",
    not: "NOT ",
    is_in: "IN",
    not_in: "NOT IN",
    empty: "IS EMPTY",
    not_empty: "IS NOT EMPTY",
    order_by: "ORDER BY ",
    current_user: "currentUser()",
    active_sprint: "activeSprint()",
    today: "today()",
    weeks: 'w',
};

const SPANISH: Keywords = Keywords {
    and: " Y ",
    or: " O ",
    not: "NO ",
    is_in: "EN",
    not_in: "NO EN",
    empty: "ESTÁ VACÍO",
    not_empty: "NO ESTÁ VACÍO",
    order_by: "ORDENAR POR ",
    current_user: "yo()",
    active_sprint: "sprintActivo()",
    today: "hoy()",
    weeks: 's',
};

pub(super) fn write(condition: Option<&Condition>, sorts: &[Sort], language: Language) -> String {
    let writer = Writer {
        language,
        words: match language {
            Language::English => &ENGLISH,
            Language::Spanish => &SPANISH,
        },
    };
    let mut parts = Vec::new();
    if let Some(condition) = condition {
        parts.push(writer.condition(condition, false));
    }
    if !sorts.is_empty() {
        let sorts: Vec<_> = sorts.iter().map(|sort| writer.sort(*sort)).collect();
        parts.push(format!("{}{}", writer.words.order_by, sorts.join(", ")));
    }
    parts.join(" ")
}

struct Writer {
    language: Language,
    words: &'static Keywords,
}

impl Writer {
    /// `inside_all`: joined by `AND`, so an `OR` needs parentheses.
    fn condition(&self, condition: &Condition, inside_all: bool) -> String {
        match condition {
            Condition::All(parts) => self.joined(parts, self.words.and, true),
            Condition::Any(parts) if inside_all => {
                format!("({})", self.joined(parts, self.words.or, false))
            }
            Condition::Any(parts) => self.joined(parts, self.words.or, false),
            Condition::Not(inner) => match inner.as_ref() {
                Condition::Test(test) => format!("{}{}", self.words.not, self.test(test)),
                other => format!("{}({})", self.words.not, self.condition(other, false)),
            },
            Condition::Test(test) => self.test(test),
        }
    }

    fn joined(&self, parts: &[Condition], by: &str, inside_all: bool) -> String {
        let parts: Vec<_> = parts
            .iter()
            .map(|part| self.condition(part, inside_all))
            .collect();
        parts.join(by)
    }

    fn test(&self, test: &Test) -> String {
        let field = test.field.name(self.language);
        match &test.check {
            Check::Compare { operator, value } => {
                format!("{field} {} {}", operator.sign(), self.value(value))
            }
            Check::In { negated, values } => {
                let keyword = if *negated {
                    self.words.not_in
                } else {
                    self.words.is_in
                };
                let values: Vec<_> = values.iter().map(|value| self.value(value)).collect();
                format!("{field} {keyword} ({})", values.join(", "))
            }
            Check::Empty { negated: false } => format!("{field} {}", self.words.empty),
            Check::Empty { negated: true } => format!("{field} {}", self.words.not_empty),
        }
    }

    fn value(&self, value: &Value) -> String {
        match value {
            Value::Text(text) => quoted_if_needed(text),
            Value::Type(kind) => words::word_of(TYPES, kind, self.language).to_owned(),
            Value::Group(group) => words::word_of(GROUPS, group, self.language).to_owned(),
            Value::Priority(priority) => {
                words::word_of(PRIORITIES, priority, self.language).to_owned()
            }
            Value::Points(points) => points.to_string(),
            Value::Day(day) => format!(
                "{:04}-{:02}-{:02}",
                day.year(),
                u8::from(day.month()),
                day.day()
            ),
            Value::Today(None) => self.words.today.to_owned(),
            Value::Today(Some(offset)) => self.moved(*offset),
            Value::CurrentUser => self.words.current_user.to_owned(),
            Value::ActiveSprint => self.words.active_sprint.to_owned(),
        }
    }

    fn moved(&self, offset: Offset) -> String {
        let sign = if offset.backwards { '-' } else { '+' };
        let unit = if offset.weeks { self.words.weeks } else { 'd' };
        format!("{} {sign} {}{unit}", self.words.today, offset.amount)
    }

    fn sort(&self, sort: Sort) -> String {
        let field = sort.field.name(self.language);
        if sort.descending {
            format!("{field} DESC")
        } else {
            field.to_owned()
        }
    }
}

fn quoted_if_needed(text: &str) -> String {
    let bare =
        !text.is_empty() && text.chars().all(words::is_word_character) && !words::is_reserved(text);
    if bare {
        text.to_owned()
    } else {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }
}
