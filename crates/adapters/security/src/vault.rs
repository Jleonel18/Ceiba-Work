use std::fmt;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use ceiba_ai::application::ports as ai;
use ceiba_ai::domain::{ApiKey, SealedKey};
use ceiba_github::application::ports::{TokenVault, VaultError};
use ceiba_github::domain::{AccessToken, SealedToken};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::digest::{SHA256, digest};

/// The fewest characters of a key: what `openssl rand -base64 32` writes is
/// longer.
pub const MIN_SECRET_KEY_LENGTH: usize = 32;

/// A key too short to be one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeakSecretKey;

/// Seals the secrets of the plugins with AES-256-GCM and the key of the
/// installation (D74), which is never in the database. Without a key it
/// seals nothing. Clones share the key.
#[derive(Clone, Default)]
pub struct SecretVault {
    key: Option<Arc<LessSafeKey>>,
}

impl fmt::Debug for SecretVault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SecretVault")
            .field("has_key", &self.key.is_some())
            .finish()
    }
}

impl SecretVault {
    /// With a key written as text, which must come from a random source:
    /// it is hashed only to give it its length, not to make it stronger.
    pub fn with_key(text: &str) -> Result<Self, WeakSecretKey> {
        if text.len() < MIN_SECRET_KEY_LENGTH {
            return Err(WeakSecretKey);
        }
        let bytes = digest(&SHA256, text.as_bytes());
        let key = UnboundKey::new(&AES_256_GCM, bytes.as_ref()).map_err(|_| WeakSecretKey)?;
        Ok(Self {
            key: Some(Arc::new(LessSafeKey::new(key))),
        })
    }
}

/// A new key, as text, from the random source of the system; `None` if it
/// fails.
pub fn new_secret_key() -> Option<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(STANDARD_NO_PAD.encode(bytes))
}

/// Why a secret was not sealed or opened: each plugin has its own.
enum Failure {
    NoKey,
    Unreadable,
}

impl SecretVault {
    fn seal_text(&self, secret: &str, purpose: &str) -> Result<String, Failure> {
        let key = self.key.as_ref().ok_or(Failure::NoKey)?;
        // Random: a repeated one would need some four thousand million seals.
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|_| Failure::Unreadable)?;
        let mut sealed = secret.as_bytes().to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(purpose.as_bytes()),
            &mut sealed,
        )
        .map_err(|_| Failure::Unreadable)?;
        let whole = [&nonce[..], &sealed].concat();
        Ok(format!("v1.{}", STANDARD_NO_PAD.encode(whole)))
    }

    /// `read` makes the secret of its text, if it is one.
    fn open_text<T>(
        &self,
        sealed: &str,
        purpose: &str,
        read: impl FnOnce(&str) -> Option<T>,
    ) -> Result<T, Failure> {
        let key = self.key.as_ref().ok_or(Failure::NoKey)?;
        let open = || {
            let mut whole = STANDARD_NO_PAD.decode(sealed.strip_prefix("v1.")?).ok()?;
            let (nonce, sealed) = whole.split_at_mut_checked(NONCE_LEN)?;
            let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
            let opened = key
                .open_in_place(nonce, Aad::from(purpose.as_bytes()), sealed)
                .ok()?;
            read(std::str::from_utf8(opened).ok()?)
        };
        open().ok_or(Failure::Unreadable)
    }
}

impl From<Failure> for VaultError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NoKey => Self::NoKey,
            Failure::Unreadable => Self::Unreadable,
        }
    }
}

impl TokenVault for SecretVault {
    fn has_key(&self) -> bool {
        self.key.is_some()
    }

    fn seal(&self, token: &AccessToken, purpose: &str) -> Result<SealedToken, VaultError> {
        let sealed = self.seal_text(token.expose(), purpose)?;
        Ok(SealedToken::from_text(sealed))
    }

    fn open(&self, sealed: &SealedToken, purpose: &str) -> Result<AccessToken, VaultError> {
        Ok(self.open_text(sealed.as_str(), purpose, AccessToken::new)?)
    }
}

impl From<Failure> for ai::VaultError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NoKey => Self::NoKey,
            Failure::Unreadable => Self::Unreadable,
        }
    }
}

impl ai::KeyVault for SecretVault {
    fn has_key(&self) -> bool {
        self.key.is_some()
    }

    fn seal(&self, key: &ApiKey, purpose: &str) -> Result<SealedKey, ai::VaultError> {
        let sealed = self.seal_text(key.expose(), purpose)?;
        Ok(SealedKey::from_text(sealed))
    }

    fn open(&self, sealed: &SealedKey, purpose: &str) -> Result<ApiKey, ai::VaultError> {
        Ok(self.open_text(sealed.as_str(), purpose, ApiKey::new)?)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_token_opens_with_its_key_and_for_its_purpose_only() {
        let vault = SecretVault::with_key(&"k".repeat(32)).unwrap();
        let token = AccessToken::new("github_pat_secret").unwrap();
        let sealed = vault.seal(&token, "one").unwrap();
        assert!(!sealed.as_str().contains("secret"));
        assert!(vault.open(&sealed, "one").unwrap() == token);
        // Never the same twice.
        assert_ne!(vault.seal(&token, "one").unwrap(), sealed);

        let unreadable = |vault: &SecretVault, sealed: &SealedToken, purpose| {
            vault.open(sealed, purpose).err() == Some(VaultError::Unreadable)
        };
        assert!(unreadable(&vault, &sealed, "two"));
        let other = SecretVault::with_key(&"o".repeat(32)).unwrap();
        assert!(unreadable(&other, &sealed, "one"));
        for text in ["", "v1.", "v1.AAAA", "v2.AAAA", "v1.*"] {
            let broken = SealedToken::from_text(text.to_owned());
            assert!(unreadable(&vault, &broken, "one"), "{text}");
        }
    }

    #[test]
    fn a_key_of_a_provider_is_sealed_like_a_token() {
        let vault = SecretVault::with_key(&"k".repeat(32)).unwrap();
        let key = ApiKey::new("sk-secret").unwrap();
        let sealed = ai::KeyVault::seal(&vault, &key, "ai/one").unwrap();
        assert!(!sealed.as_str().contains("secret"));
        assert!(ai::KeyVault::open(&vault, &sealed, "ai/one").unwrap() == key);
        let refused = ai::KeyVault::open(&vault, &sealed, "ai/two").err();
        assert_eq!(refused, Some(ai::VaultError::Unreadable));
        let refused = ai::KeyVault::seal(&SecretVault::default(), &key, "ai/one").err();
        assert_eq!(refused, Some(ai::VaultError::NoKey));
    }

    #[test]
    fn without_a_key_nothing_is_sealed() {
        let vault = SecretVault::default();
        let token = AccessToken::new("github_pat_secret").unwrap();
        assert!(!vault.has_key());
        assert_eq!(vault.seal(&token, "one").err(), Some(VaultError::NoKey));
        assert_eq!(SecretVault::with_key("short").err(), Some(WeakSecretKey));
    }
}
