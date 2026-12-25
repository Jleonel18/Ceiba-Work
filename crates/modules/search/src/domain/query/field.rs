//! The fields of a query: their words in both languages and what each one
//! admits. One table, which the parser, the writer and the checks share.

use crate::domain::Language;

/// A field a query can test or sort by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    Key,
    Type,
    Status,
    Group,
    Assignee,
    Reporter,
    Priority,
    Points,
    Label,
    Sprint,
    Version,
    Parent,
    Start,
    Due,
    Created,
    Updated,
    Title,
    Description,
    Text,
    Rank,
}

/// What the values of a field are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A text: a key, a name of the project, a label or words.
    Text,
    Type,
    Group,
    Priority,
    Person,
    Points,
    Sprint,
    Date,
}

pub(super) struct Spec {
    field: Field,
    english: &'static str,
    spanish: &'static str,
    /// Other words accepted, already folded.
    others: &'static [&'static str],
    pub(super) kind: Kind,
    /// `=`, `!=` and `IN`.
    pub(super) equals: bool,
    /// `>`, `>=`, `<` and `<=`.
    pub(super) orders: bool,
    /// `~` and `!~`.
    pub(super) matches: bool,
    /// `IS EMPTY`.
    pub(super) empties: bool,
    pub(super) sorts: bool,
}

const fn spec(
    field: Field,
    english: &'static str,
    spanish: &'static str,
    others: &'static [&'static str],
    kind: Kind,
    admits: &str,
) -> Spec {
    Spec {
        field,
        english,
        spanish,
        others,
        kind,
        equals: has(admits, b'='),
        orders: has(admits, b'<'),
        matches: has(admits, b'~'),
        empties: has(admits, b'e'),
        sorts: has(admits, b's'),
    }
}

const fn has(admits: &str, sign: u8) -> bool {
    let bytes = admits.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == sign {
            return true;
        }
        index += 1;
    }
    false
}

/// In the order of [`Field`]. The last column is what the field admits:
/// `=` equality and lists, `<` comparisons, `~` containing, `e` empty, `s`
/// sorting.
#[rustfmt::skip]
const FIELDS: [Spec; 20] = [
    spec(Field::Key, "key", "clave", &[], Kind::Text, "=s"),
    spec(Field::Type, "type", "tipo", &[], Kind::Type, "=s"),
    spec(Field::Status, "status", "estado", &[], Kind::Text, "=s"),
    spec(Field::Group, "group", "grupo", &["statuscategory"], Kind::Group, "=s"),
    spec(Field::Assignee, "assignee", "asignado", &[], Kind::Person, "=es"),
    spec(Field::Reporter, "reporter", "creador", &["informador"], Kind::Person, "=s"),
    spec(Field::Priority, "priority", "prioridad", &[], Kind::Priority, "=<es"),
    spec(Field::Points, "points", "puntos", &[], Kind::Points, "=<es"),
    spec(Field::Label, "label", "etiqueta", &["labels", "etiquetas"], Kind::Text, "=e"),
    spec(Field::Sprint, "sprint", "sprint", &[], Kind::Sprint, "=es"),
    spec(Field::Version, "version", "versión", &[], Kind::Text, "=es"),
    spec(Field::Parent, "parent", "padre", &["epic", "epica"], Kind::Text, "=es"),
    spec(Field::Start, "start", "inicio", &[], Kind::Date, "=<es"),
    spec(Field::Due, "due", "vencimiento", &["vence"], Kind::Date, "=<es"),
    spec(Field::Created, "created", "creada", &[], Kind::Date, "=<s"),
    spec(Field::Updated, "updated", "actualizada", &[], Kind::Date, "=<s"),
    spec(Field::Title, "title", "título", &[], Kind::Text, "=~s"),
    spec(Field::Description, "description", "descripción", &[], Kind::Text, "~es"),
    spec(Field::Text, "text", "texto", &[], Kind::Text, "~"),
    spec(Field::Rank, "rank", "orden", &[], Kind::Text, "s"),
];

impl Field {
    pub(super) fn spec(self) -> &'static Spec {
        &FIELDS[self as usize]
    }

    /// Its canonical name in a language.
    pub fn name(self, language: Language) -> &'static str {
        match language {
            Language::English => self.spec().english,
            Language::Spanish => self.spec().spanish,
        }
    }

    /// The field a folded word names, in either language.
    pub(super) fn named(word: &str) -> Option<Self> {
        FIELDS
            .iter()
            .find(|spec| {
                spec.english == word
                    || super::fold::fold(spec.spanish) == word
                    || spec.others.contains(&word)
            })
            .map(|spec| spec.field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_follows_the_order_of_the_fields() {
        for (index, spec) in FIELDS.iter().enumerate() {
            assert_eq!(spec.field as usize, index);
        }
    }

    #[test]
    fn every_canonical_name_reads_back() {
        for spec in &FIELDS {
            for language in [Language::English, Language::Spanish] {
                let word = super::super::fold::fold(spec.field.name(language));
                assert_eq!(Field::named(&word), Some(spec.field));
            }
        }
    }
}
