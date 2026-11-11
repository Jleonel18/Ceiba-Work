use crate::application::ports::{PasswordHasher, SecurityError};
use crate::domain::{Password, PasswordHash};

const PREFIX: &str = "fake-hash:";

/// Fast, predictable stand-in for Argon2id, for tests only: stores the
/// password reversed after a prefix. Not secure at all, but it never keeps
/// the plaintext as it was typed.
#[derive(Debug, Default, Clone, Copy)]
pub struct FakePasswordHasher;

fn fake_hash(plaintext: &str) -> String {
    format!("{PREFIX}{}", plaintext.chars().rev().collect::<String>())
}

impl PasswordHasher for FakePasswordHasher {
    fn hash(&self, password: &Password) -> Result<PasswordHash, SecurityError> {
        Ok(PasswordHash::new(fake_hash(password.expose())))
    }

    fn verify(&self, plaintext: &str, hash: &PasswordHash) -> Result<bool, SecurityError> {
        if !hash.as_str().starts_with(PREFIX) {
            return Err(SecurityError {
                message: "not a hash of the fake hasher".to_owned(),
            });
        }
        Ok(hash.as_str() == fake_hash(plaintext))
    }
}
