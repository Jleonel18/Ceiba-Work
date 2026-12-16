/// Reason why a plaintext password breaks the password policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordPolicyViolation {
    TooShort,
    MissingUppercase,
    MissingLowercase,
    MissingSymbol,
}

/// A plaintext password that satisfies the password policy.
///
/// It only lives in memory while a use case runs: it is never stored and it
/// deliberately has no `Debug`, so it cannot end up in a log.
pub struct Password(String);

impl Password {
    /// Minimum number of characters.
    pub const MIN_LENGTH: usize = 8;

    /// Validates the policy: at least [`Self::MIN_LENGTH`] characters, one
    /// uppercase letter, one lowercase letter and one symbol.
    pub fn new(plaintext: &str) -> Result<Self, PasswordPolicyViolation> {
        if plaintext.chars().count() < Self::MIN_LENGTH {
            return Err(PasswordPolicyViolation::TooShort);
        }
        if !plaintext.chars().any(char::is_uppercase) {
            return Err(PasswordPolicyViolation::MissingUppercase);
        }
        if !plaintext.chars().any(char::is_lowercase) {
            return Err(PasswordPolicyViolation::MissingLowercase);
        }
        if !plaintext.chars().any(is_symbol) {
            return Err(PasswordPolicyViolation::MissingSymbol);
        }
        Ok(Self(plaintext.to_owned()))
    }

    /// The plaintext, for the password hasher only.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// A symbol is anything that is not a letter, a digit or whitespace.
fn is_symbol(character: char) -> bool {
    !character.is_alphanumeric() && !character.is_whitespace()
}

/// One-way hash of a password, the only form in which it is stored.
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordHash(String);

/// Hides the hash, which can be attacked offline, so it does not end up in
/// a log by accident (D64).
impl std::fmt::Debug for PasswordHash {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PasswordHash(****)")
    }
}

impl PasswordHash {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_debug_hides_the_hash() {
        let hash = PasswordHash::new("$argon2id$v=19$secret");
        assert_eq!(format!("{hash:?}"), "PasswordHash(****)");
    }
}
