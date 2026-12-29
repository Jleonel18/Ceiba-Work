//! What Ceiba signs of a program, and with which key it is checked (E11-6).

use ring::signature::{ED25519, UnparsedPublicKey};

/// The key given when building, in hex. Without it, the one of the file
/// `ceiba-plugins.pub` is used.
pub const CEIBA_KEY: Option<&str> = option_env!("CEIBA_PLUGIN_KEY");

const KEY_FILE: &str = include_str!("../ceiba-plugins.pub");

/// The bytes of an Ed25519 signature.
pub(crate) const SIGNATURE_LENGTH: usize = 64;

/// The public key that says which programs are Ceiba's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramKey([u8; 32]);

impl ProgramKey {
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    /// Reads its 64 hexadecimal digits.
    pub fn from_hex(text: &str) -> Option<Self> {
        let text = text.trim().as_bytes();
        if text.len() != 64 {
            return None;
        }
        let digit = |byte: u8| char::from(byte).to_digit(16);
        let mut key = [0; 32];
        for (byte, pair) in key.iter_mut().zip(text.as_chunks::<2>().0) {
            let [high, low] = *pair;
            *byte = u8::try_from(digit(high)? * 16 + digit(low)?).ok()?;
        }
        Some(Self(key))
    }

    pub fn to_hex(self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// Whether `signature` is its signature of that program, for that
    /// plugin, version and system.
    pub fn verifies(
        self,
        plugin: &str,
        version: &str,
        system: &str,
        program: &[u8],
        signature: &[u8],
    ) -> bool {
        let message = signed_message(plugin, version, system, program);
        UnparsedPublicKey::new(&ED25519, self.0)
            .verify(&message, signature)
            .is_ok()
    }
}

/// The key of this build. `None` if it has none: it downloads nothing.
pub fn ceiba_key() -> Option<ProgramKey> {
    let given = CEIBA_KEY.filter(|key| !key.trim().is_empty());
    let text = given.or_else(|| {
        let mut lines = KEY_FILE.lines().map(str::trim);
        lines.find(|line| !line.is_empty() && !line.starts_with('#'))
    })?;
    ProgramKey::from_hex(text)
}

/// The system of this build, as the names of the programs say it, such as
/// `linux-x86_64`.
pub fn system() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// What is signed: not only the program, but also what it is for, so that
/// none takes the place of another, or of a newer one. No part has a zero
/// byte, which keeps them apart.
pub(crate) fn signed_message(plugin: &str, version: &str, system: &str, program: &[u8]) -> Vec<u8> {
    let mut message = b"ceiba plugin program 1\0".to_vec();
    for part in [plugin, version, system] {
        message.extend_from_slice(part.as_bytes());
        message.push(0);
    }
    message.extend_from_slice(program);
    message
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_key_is_read_from_its_hex() {
        let hex = "00ff10".repeat(11)[..64].to_owned();
        let key = ProgramKey::from_hex(&format!(" {hex}\n")).unwrap();
        assert_eq!(key.to_hex(), hex);
        for wrong in ["", "00", &"g".repeat(64), &"0".repeat(66), &"ñ".repeat(32)] {
            assert_eq!(ProgramKey::from_hex(wrong), None, "{wrong}");
        }
        // Signs are not digits, although number parsers take them.
        assert_eq!(ProgramKey::from_hex(&"+1".repeat(32)), None);
    }

    /// A mistake in `ceiba-plugins.pub` would leave the application without
    /// a key, and so without plugins, in silence.
    #[test]
    fn this_build_has_a_key() {
        assert!(ceiba_key().is_some());
    }
}
