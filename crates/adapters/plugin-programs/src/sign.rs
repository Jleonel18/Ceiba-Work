//! Signing the programs, for whoever releases Ceiba. The application only
//! verifies.

use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

use crate::signature::{ProgramKey, SIGNATURE_LENGTH, signed_message};

/// The key could not be made or used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SigningError;

/// A new key: the private one, as PKCS#8, and the public one.
pub fn new_key() -> Result<(Vec<u8>, ProgramKey), SigningError> {
    let document =
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| SigningError)?;
    let pkcs8 = document.as_ref().to_vec();
    let pair = Ed25519KeyPair::from_pkcs8(&pkcs8).map_err(|_| SigningError)?;
    let public = ProgramKey::from_bytes(pair.public_key().as_ref()).ok_or(SigningError)?;
    Ok((pkcs8, public))
}

/// The signature of a program of `plugin` (its identifier), for a version of
/// the application and a system.
pub fn sign(
    pkcs8: &[u8],
    plugin: &str,
    version: &str,
    system: &str,
    program: &[u8],
) -> Result<[u8; SIGNATURE_LENGTH], SigningError> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8).map_err(|_| SigningError)?;
    let signature = pair.sign(&signed_message(plugin, version, system, program));
    signature.as_ref().try_into().map_err(|_| SigningError)
}
