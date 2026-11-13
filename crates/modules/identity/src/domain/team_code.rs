use std::fmt;

/// Letters and digits a team code is made of: 32 symbols, without the ones
/// people mix up when reading or dictating (`I`/`1`, `O`/`0`).
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// The text is not a team code: wrong length or a symbol out of the alphabet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTeamCode;

/// Registration code of an organization: its team shares it so that only
/// people who have it can create an account and join it (D19). It is unique
/// in the server and only works there.
///
/// It is an invitation, not a personal password: the Owner and the Admins can
/// always read it to pass it on, and regenerating it cancels the previous
/// one.
#[derive(Clone, PartialEq, Eq)]
pub struct TeamCode {
    /// The symbols alone, in upper case and without separators.
    symbols: String,
}

impl TeamCode {
    /// Number of symbols, shown in groups of [`Self::GROUP`].
    pub const LENGTH: usize = 12;
    const GROUP: usize = 4;

    /// Reads a code as a person types it: upper or lower case, with or
    /// without the hyphens, with spaces around or between the groups.
    pub fn parse(text: &str) -> Result<Self, InvalidTeamCode> {
        let symbols: String = text
            .chars()
            .filter(|character| *character != '-' && !character.is_whitespace())
            .map(|character| character.to_ascii_uppercase())
            .collect();
        let valid = symbols.len() == Self::LENGTH
            && symbols.bytes().all(|symbol| ALPHABET.contains(&symbol));
        if valid {
            Ok(Self { symbols })
        } else {
            Err(InvalidTeamCode)
        }
    }

    /// Builds a code from random bytes. The randomness comes from outside:
    /// the domain does no input or output.
    ///
    /// The alphabet has 32 symbols and a byte has 256 values, so every symbol
    /// is equally likely.
    pub fn from_entropy(bytes: [u8; Self::LENGTH]) -> Self {
        let symbols = bytes
            .iter()
            .map(|byte| char::from(ALPHABET[usize::from(*byte) % ALPHABET.len()]))
            .collect();
        Self { symbols }
    }

    /// Whether both codes are the same, taking the same time whether they
    /// differ at the first symbol or at the last.
    pub fn matches(&self, other: &Self) -> bool {
        let difference = self
            .symbols
            .bytes()
            .zip(other.symbols.bytes())
            .fold(0, |difference, (one, other)| difference | (one ^ other));
        difference == 0
    }
}

/// Writes the code as it is shared: `K7QM-2XRD-9TFA`.
impl fmt::Display for TeamCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, symbol) in self.symbols.chars().enumerate() {
            if index > 0 && index % Self::GROUP == 0 {
                formatter.write_str("-")?;
            }
            write!(formatter, "{symbol}")?;
        }
        Ok(())
    }
}

/// Hides the code, so it does not end up in a log by accident.
impl fmt::Debug for TeamCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TeamCode(****)")
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn is_written_in_three_groups() {
        let code = TeamCode::parse("K7QM2XRD9TFA").unwrap();
        assert_eq!(code.to_string(), "K7QM-2XRD-9TFA");
    }

    #[test]
    fn is_read_however_a_person_types_it() {
        let code = TeamCode::parse("K7QM-2XRD-9TFA").unwrap();
        for typed in ["k7qm-2xrd-9tfa", "K7QM2XRD9TFA", " k7qm 2xrd 9tfa "] {
            assert!(TeamCode::parse(typed).unwrap().matches(&code), "{typed:?}");
        }
    }

    #[test]
    fn rejects_what_is_not_a_code() {
        for text in ["", "K7QM-2XRD", "K7QM-2XRD-9TFA-AAAA", "K7QM-2XRD-9TF!"] {
            assert_eq!(TeamCode::parse(text), Err(InvalidTeamCode), "{text:?}");
        }
    }

    #[test]
    fn rejects_the_symbols_that_are_easy_to_mix_up() {
        for symbol in ['I', 'O', '0', '1'] {
            let text = format!("K7QM-2XRD-9TF{symbol}");
            assert_eq!(TeamCode::parse(&text), Err(InvalidTeamCode), "{text:?}");
        }
    }

    #[test]
    fn different_codes_do_not_match() {
        let code = TeamCode::parse("K7QM-2XRD-9TFA").unwrap();
        assert!(!code.matches(&TeamCode::parse("K7QM-2XRD-9TFB").unwrap()));
        assert!(!code.matches(&TeamCode::parse("A7QM-2XRD-9TFA").unwrap()));
    }

    #[test]
    fn random_bytes_always_give_a_valid_code() {
        let code = TeamCode::from_entropy([0, 1, 31, 32, 33, 63, 64, 127, 128, 200, 254, 255]);
        assert_eq!(code.to_string(), "AB9A-B9A9-AJ89");
        assert!(TeamCode::parse(&code.to_string()).unwrap().matches(&code));
    }

    #[test]
    fn debug_does_not_show_the_code() {
        let code = TeamCode::parse("K7QM-2XRD-9TFA").unwrap();
        assert_eq!(format!("{code:?}"), "TeamCode(****)");
    }
}
