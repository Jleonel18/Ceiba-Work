//! The dialog to create a project (E2-1), as approved in
//! `docs/mockups/crear-proyecto.html` (D32).
//!
//! It only checks that the name and the key are there; the other rules live
//! in the domain, and the dialog writes the words of each error code the API
//! answers (D30).

use crate::app::Ticket;
use crate::gateway::{Failure, ProjectTemplate};

/// The longest name the domain accepts, for the counter of the field.
pub const NAME_MAX_LENGTH: usize = 80;

/// The longest key the domain accepts; the suggestion never goes past it.
pub const KEY_MAX_LENGTH: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    /// Empty: nothing was sent.
    Missing,
    /// `project_name_too_long`.
    TooLong,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyError {
    /// Empty: nothing was sent.
    Missing,
    /// `project_key_too_short`.
    TooShort,
    /// `project_key_too_long`.
    TooLong,
    /// `project_key_invalid_character`.
    InvalidCharacter,
    /// `project_key_starts_with_digit`.
    StartsWithDigit,
    /// `project_key_taken`, with the key as the domain keeps it.
    Taken(String),
}

impl KeyError {
    /// The error of the field for a code of the API about the key, with the
    /// key as it was sent.
    pub(crate) fn of(code: &str, key: &str) -> Option<Self> {
        match code {
            "project_key_too_short" => Some(Self::TooShort),
            "project_key_too_long" => Some(Self::TooLong),
            "project_key_invalid_character" => Some(Self::InvalidCharacter),
            "project_key_starts_with_digit" => Some(Self::StartsWithDigit),
            "project_key_taken" => Some(Self::Taken(key.trim().to_owned())),
            _ => None,
        }
    }
}

/// An answer that belongs to no field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateNotice {
    /// A code the dialog has no words for, explained by its kind (E19-3).
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateDialog {
    pub(crate) name: String,
    pub(crate) key: String,
    /// The person wrote the key: the name no longer suggests it.
    pub(crate) key_touched: bool,
    pub(crate) template: ProjectTemplate,
    /// The attempt on its way, if any: only its answer counts.
    pub(crate) pending: Option<Ticket>,
    pub(crate) name_error: Option<NameError>,
    pub(crate) key_error: Option<KeyError>,
    pub(crate) notice: Option<CreateNotice>,
}

impl Default for CreateDialog {
    fn default() -> Self {
        Self {
            name: String::new(),
            key: String::new(),
            key_touched: false,
            template: ProjectTemplate::Scrum,
            pending: None,
            name_error: None,
            key_error: None,
            notice: None,
        }
    }
}

impl CreateDialog {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Always in upper case, as the domain keeps it.
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn template(&self) -> ProjectTemplate {
        self.template
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn name_error(&self) -> Option<NameError> {
        self.name_error
    }

    pub fn key_error(&self) -> Option<&KeyError> {
        self.key_error.as_ref()
    }

    pub fn notice(&self) -> Option<CreateNotice> {
        self.notice
    }

    /// Characters in the name, for the counter «n / 80».
    pub fn name_length(&self) -> usize {
        self.name.chars().count()
    }

    /// The counter is marked as an error past the limit.
    pub fn name_over_limit(&self) -> bool {
        self.name_length() > NAME_MAX_LENGTH
    }
}

/// The key the name suggests until the person writes one (D32): the
/// initials of its words without articles or prepositions, or the first
/// three letters of a single word; without accents, without digits at the
/// start and with ten characters at most.
pub fn suggest_key(name: &str) -> String {
    let words: Vec<String> = name
        .split_whitespace()
        .map(|word| {
            word.chars()
                .map(without_accent)
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
        })
        .filter(|word| !word.is_empty() && !SKIPPED_WORDS.contains(&word.to_lowercase().as_str()))
        .collect();
    let letters: String = match words.as_slice() {
        [] => String::new(),
        // Digits cannot start a key, so they are skipped before taking the
        // three letters: «2027Plan» suggests `PLA`.
        [word] => word
            .trim_start_matches(|character: char| character.is_ascii_digit())
            .chars()
            .take(3)
            .collect(),
        words => words
            .iter()
            .filter_map(|word| word.chars().next())
            .collect(),
    };
    letters
        .to_ascii_uppercase()
        .trim_start_matches(|character: char| character.is_ascii_digit())
        .chars()
        .take(KEY_MAX_LENGTH)
        .collect()
}

/// Articles and prepositions that give no initial to the key, in Spanish
/// and in English (E13-5).
const SKIPPED_WORDS: [&str; 21] = [
    "de", "del", "la", "las", "el", "los", "un", "una", "unos", "unas", "y", "e", "en", "para",
    "con", "a", "an", "the", "of", "and", "for",
];

/// The letter without its accent; the key only takes ASCII (D30).
fn without_accent(character: char) -> char {
    match character {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'A',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'É' | 'È' | 'Ë' | 'Ê' => 'E',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'O',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ç' => 'c',
        'Ç' => 'C',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::suggest_key;

    #[test]
    fn suggests_from_the_name() {
        assert_eq!(suggest_key("Portal de clientes"), "PC");
        assert_eq!(suggest_key("Infraestructura"), "INF");
        assert_eq!(suggest_key("Año 2027"), "A2");
        assert_eq!(suggest_key("2027 plan"), "P");
        assert_eq!(suggest_key("2027Plan"), "PLA");
        assert_eq!(suggest_key("Un Portal de Clientes"), "PC");
        assert_eq!(suggest_key("   "), "");
        assert_eq!(suggest_key("a b c d e f g h i j k l m"), "BCDFGHIJKL");
    }
}
