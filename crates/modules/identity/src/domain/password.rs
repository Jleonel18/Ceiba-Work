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
        // Red phase (BDD): signature only, no logic yet.
        let _ = plaintext;
        todo!("password policy: green iteration of E1-1")
    }

    /// The plaintext, for the password hasher only.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// One-way hash of a password, the only form in which it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordHash(String);

impl PasswordHash {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
