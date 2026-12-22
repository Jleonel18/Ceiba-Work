use ceiba_kernel::is_storable;

/// Why a text is not a valid issue title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleViolation {
    /// Empty, or only spaces.
    Empty,
    /// More than [`IssueTitle::MAX_CHARS`] characters.
    TooLong,
    /// The NUL character, which not every storage engine can keep.
    InvalidCharacter,
}

/// The title of an issue: 1 to 255 characters, like the summary of Jira,
/// kept without the spaces at its sides (D40).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IssueTitle(String);

impl IssueTitle {
    pub const MAX_CHARS: usize = 255;

    pub fn new(text: &str) -> Result<Self, TitleViolation> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(TitleViolation::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(TitleViolation::TooLong);
        }
        if !is_storable(trimmed) {
            return Err(TitleViolation::InvalidCharacter);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_kept_without_spaces_at_the_sides() {
        assert_eq!(
            IssueTitle::new("  Publicar la aplicación  ").map(|title| title.as_str().to_owned()),
            Ok("Publicar la aplicación".to_owned())
        );
    }

    #[test]
    fn a_title_has_one_to_255_characters() {
        assert_eq!(IssueTitle::new(""), Err(TitleViolation::Empty));
        assert_eq!(IssueTitle::new(" \t "), Err(TitleViolation::Empty));
        // Characters, not bytes: 255 accented letters are still valid.
        assert!(IssueTitle::new(&"é".repeat(255)).is_ok());
        assert_eq!(
            IssueTitle::new(&"é".repeat(256)),
            Err(TitleViolation::TooLong)
        );
        assert_eq!(
            IssueTitle::new("Publi\0car"),
            Err(TitleViolation::InvalidCharacter)
        );
        // The spaces at the sides do not count.
        assert!(IssueTitle::new(&format!("  {}  ", "a".repeat(255))).is_ok());
    }
}
