use std::fmt;
use std::str::FromStr;

/// A language the product speaks (D35): Spanish, the default, or English.
///
/// The interface keeps the one each person chose; the domain only needs it
/// to name the data a template prepares, such as the initial statuses of a
/// workflow, in the language of whoever created the project (D37). Those
/// names are data afterwards and are never translated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    Spanish,
    English,
}

impl Language {
    /// The language tag it is stored and sent as: `es` or `en`.
    pub fn as_tag(self) -> &'static str {
        match self {
            Self::Spanish => "es",
            Self::English => "en",
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_tag())
    }
}

/// The text is not the tag of a language the product speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownLanguage;

impl FromStr for Language {
    type Err = UnknownLanguage;

    /// Reads exactly `es` or `en`, as [`Language::as_tag`] writes them.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "es" => Ok(Self::Spanish),
            "en" => Ok(Self::English),
            _ => Err(UnknownLanguage),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_is_the_default() {
        assert_eq!(Language::default(), Language::Spanish);
    }

    #[test]
    fn a_language_survives_a_round_trip_through_its_tag() {
        for language in [Language::Spanish, Language::English] {
            assert_eq!(language.as_tag().parse(), Ok(language));
        }
        assert_eq!("ES".parse::<Language>(), Err(UnknownLanguage));
        assert_eq!("fr".parse::<Language>(), Err(UnknownLanguage));
    }
}
