//! The language of the interface (E13-5, D35): which one is chosen, never
//! its words, which the views put (D34).

/// A language the interface is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    /// The default of the product.
    #[default]
    Spanish,
    English,
}

impl Language {
    /// The language to start with: the one this browser remembers, else
    /// the first of the browser's preferred languages (`navigator.languages`,
    /// in order) that is Spanish or English, else Spanish.
    pub fn choose<T: AsRef<str>>(remembered: Option<Self>, preferred: &[T]) -> Self {
        remembered
            .or_else(|| preferred.iter().find_map(|tag| Self::of_tag(tag.as_ref())))
            .unwrap_or_default()
    }

    /// The language of a tag such as `es-MX` or `en`, by its primary
    /// subtag, whatever its case; any other language is none of ours.
    fn of_tag(tag: &str) -> Option<Self> {
        let primary = tag.trim().split(['-', '_']).next()?;
        if primary.eq_ignore_ascii_case("es") {
            Some(Self::Spanish)
        } else if primary.eq_ignore_ascii_case("en") {
            Some(Self::English)
        } else {
            None
        }
    }

    /// The BCP 47 tag of the language, for the `lang` of the page and for
    /// the browser storage.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    /// The language a tag written by [`Language::tag`] names.
    pub fn from_tag(tag: &str) -> Option<Self> {
        Self::of_tag(tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_with_a_region_or_odd_case_counts_by_its_language() {
        assert_eq!(Language::from_tag("es-419"), Some(Language::Spanish));
        assert_eq!(Language::from_tag("EN_us"), Some(Language::English));
        assert_eq!(Language::from_tag("eng"), None);
        assert_eq!(Language::from_tag(""), None);
    }

    #[test]
    fn every_tag_reads_back() {
        for language in [Language::Spanish, Language::English] {
            assert_eq!(Language::from_tag(language.tag()), Some(language));
        }
    }
}
