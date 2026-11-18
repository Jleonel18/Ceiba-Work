//! The dialog to create a project (E2-1), as approved in
//! `docs/mockups/crear-proyecto.html` (D32).
//!
//! It only checks that the name and the key are there; the other rules live
//! in the domain, and the dialog writes the words of each error code the API
//! answers (D30).

use crate::gateway::ProjectTemplate;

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

/// An answer that belongs to no field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateNotice {
    Unexpected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateDialog {
    pub(crate) name: String,
    pub(crate) key: String,
    /// The person wrote the key: the name no longer suggests it.
    pub(crate) key_touched: bool,
    pub(crate) template: ProjectTemplate,
    pub(crate) sending: bool,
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
            sending: false,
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
        self.sending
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
    let _ = name;
    todo!("suggest a key")
}
