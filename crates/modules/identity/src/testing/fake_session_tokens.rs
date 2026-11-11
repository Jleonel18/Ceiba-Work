use std::sync::atomic::{AtomicU64, Ordering};

use crate::application::ports::{SecurityError, SessionTokens};
use crate::domain::{SessionToken, SessionTokenHash};

/// Predictable stand-in for random tokens, for tests only: `token-1`,
/// `token-2`... hashed by reversing them after a prefix.
#[derive(Debug, Default)]
pub struct FakeSessionTokens {
    issued: AtomicU64,
}

impl SessionTokens for FakeSessionTokens {
    fn generate(&self) -> Result<SessionToken, SecurityError> {
        let number = self.issued.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(SessionToken::new(format!("token-{number}")))
    }

    fn hash(&self, token: &str) -> SessionTokenHash {
        SessionTokenHash::new(format!(
            "fake-token-hash:{}",
            token.chars().rev().collect::<String>()
        ))
    }
}
