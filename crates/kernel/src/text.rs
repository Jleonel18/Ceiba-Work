//! The one rule every free text shares, whatever module it belongs to.

/// Whether the text can be kept by every storage engine. PostgreSQL has no
/// way to store the NUL character (`U+0000`), and SQLite does: a text that
/// carried it would work in local mode and fail on a server. The domain
/// refuses it when the text is built, so both engines behave the same.
pub fn is_storable(text: &str) -> bool {
    !text.contains('\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_nul_character_cannot_be_stored() {
        assert!(is_storable(""));
        assert!(is_storable("Línea uno\n\tlínea dos 🌱"));
        assert!(!is_storable("a\0b"));
        assert!(!is_storable("\0"));
    }
}
