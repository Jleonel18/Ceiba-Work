use serde_json::{Map, Value};

use super::ports::CoreError;

fn refused<T>(reason: String) -> Result<T, CoreError> {
    Err(CoreError::Refused(reason))
}

/// The arguments an assistant gave to a tool, read with errors it can
/// understand.
#[derive(Debug, Clone, Copy)]
pub(super) struct Arguments<'a>(pub(super) &'a Map<String, Value>);

impl Arguments<'_> {
    /// Refuses a field the tool does not know: ignoring a misspelled one
    /// would look as if it had been done.
    pub(super) fn only(&self, known: &[&str]) -> Result<(), CoreError> {
        match self.0.keys().find(|key| !known.contains(&key.as_str())) {
            None => Ok(()),
            Some(key) => refused(format!(
                "{key} is not a field of this tool. The fields are: {}.",
                known.join(", ")
            )),
        }
    }

    pub(super) fn text(&self, name: &str) -> Result<String, CoreError> {
        match self.maybe_text(name)? {
            Some(text) => Ok(text),
            None => refused(format!("{name} is missing.")),
        }
    }

    pub(super) fn maybe_text(&self, name: &str) -> Result<Option<String>, CoreError> {
        match self.0.get(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => refused(format!("{name} must be text.")),
        }
    }

    /// A field that can be emptied: `None` if it was not given, and
    /// `Some(None)` if it was given as null.
    pub(super) fn clearable_text(&self, name: &str) -> Result<Option<Option<String>>, CoreError> {
        match self.0.get(name) {
            None => Ok(None),
            Some(Value::Null) => Ok(Some(None)),
            Some(Value::String(text)) => Ok(Some(Some(text.clone()))),
            Some(_) => refused(format!("{name} must be text, or null to empty it.")),
        }
    }

    pub(super) fn clearable_number(&self, name: &str) -> Result<Option<Option<u32>>, CoreError> {
        let Some(value) = self.0.get(name) else {
            return Ok(None);
        };
        if value.is_null() {
            return Ok(Some(None));
        }
        match value.as_u64().and_then(|number| u32::try_from(number).ok()) {
            Some(number) => Ok(Some(Some(number))),
            None => refused(format!(
                "{name} must be a whole number, or null to empty it."
            )),
        }
    }

    pub(super) fn number(&self, name: &str) -> Result<Option<usize>, CoreError> {
        match self.0.get(name) {
            None => Ok(None),
            Some(value) => match value
                .as_u64()
                .and_then(|number| usize::try_from(number).ok())
            {
                Some(number) => Ok(Some(number)),
                None => refused(format!("{name} must be a whole number.")),
            },
        }
    }

    pub(super) fn texts(&self, name: &str) -> Result<Option<Vec<String>>, CoreError> {
        let Some(value) = self.0.get(name) else {
            return Ok(None);
        };
        let texts = value.as_array().and_then(|values| {
            let texts = values.iter().map(|value| value.as_str().map(str::to_owned));
            texts.collect::<Option<Vec<_>>>()
        });
        match texts {
            Some(texts) => Ok(Some(texts)),
            None => refused(format!("{name} must be a list of texts.")),
        }
    }
}
