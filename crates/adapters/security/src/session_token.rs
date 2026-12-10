use std::fmt::Write as _;

use blake2::{Blake2b256, Digest};
use ceiba_identity::application::ports::{SecurityError, SessionTokens};
use ceiba_identity::domain::{SessionToken, SessionTokenHash};

/// Random bytes in a token: 256 bits, impossible to guess.
const TOKEN_BYTES: usize = 32;

/// Session tokens from the random source of the system, hashed with
/// BLAKE2b-256.
///
/// The token is already random and long, so a fast hash is enough to keep
/// a stolen copy of the database from being usable; a slow one such as
/// Argon2id would only slow down every request.
#[derive(Debug, Default, Clone, Copy)]
pub struct RandomSessionTokens;

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            // Writing to a `String` never fails.
            let _ = write!(text, "{byte:02x}");
            text
        })
}

impl SessionTokens for RandomSessionTokens {
    fn generate(&self) -> Result<SessionToken, SecurityError> {
        let mut bytes = [0; TOKEN_BYTES];
        getrandom::fill(&mut bytes).map_err(|error| SecurityError {
            message: format!("the random source of the system failed: {error}"),
        })?;
        Ok(SessionToken::new(hex(&bytes)))
    }

    fn hash(&self, token: &str) -> SessionTokenHash {
        SessionTokenHash::new(hex(&Blake2b256::digest(token.as_bytes())))
    }
}
