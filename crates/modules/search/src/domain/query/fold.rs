//! How texts are compared: without telling apart capitals or accents.

/// The text in lower case and without the accents of Spanish.
pub(in crate::domain) fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        // An accent typed as a mark of its own, after its letter.
        .filter(|character| !is_accent_mark(*character))
        .map(|character| match character {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

pub(super) fn is_accent_mark(character: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&character)
}

#[cfg(test)]
mod tests {
    use super::fold;

    #[test]
    fn capitals_and_accents_do_not_count() {
        assert_eq!(fold("ÁÉÍÓÚÜÑ áéíóúüñ"), "aeiouun aeiouun");
        assert_eq!(fold("Versio\u{301}n"), "version");
    }
}
