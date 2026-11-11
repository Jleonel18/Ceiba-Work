//! Session tokens come from the random source of the system and are hashed
//! with BLAKE2b-256.

#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use ceiba_identity::application::ports::SessionTokens;
use ceiba_security::RandomSessionTokens;

fn tokens(how_many: usize) -> Vec<String> {
    (0..how_many)
        .map(|_| RandomSessionTokens.generate().unwrap().expose().to_owned())
        .collect()
}

#[test]
fn a_token_is_256_random_bits_in_hexadecimal() {
    for token in tokens(100) {
        assert_eq!(token.len(), 64, "{token}");
        assert!(
            token
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }
}

#[test]
fn tokens_do_not_repeat() {
    let generated = tokens(1000);
    let distinct: HashSet<_> = generated.iter().collect();
    assert_eq!(distinct.len(), generated.len());
}

/// Expected values computed with the BLAKE2b of the Python standard library
/// (`hashlib.blake2b(data, digest_size=32)`), an independent implementation.
#[test]
fn hashes_with_blake2b_256() {
    assert_eq!(
        RandomSessionTokens.hash("token-de-prueba").as_str(),
        "4ca78368a1364f46148c934e4da56e0b3a996e70a1ec0744d57a2c11394944b4"
    );
    assert_eq!(
        RandomSessionTokens.hash("").as_str(),
        "0e5751c026e543b2e8ab2eb06099daa1d1e5df47778f7787faab45cdf12fe3a8"
    );
}

#[test]
fn the_hash_is_always_the_same_and_never_the_token() {
    let token = RandomSessionTokens.generate().unwrap();
    let hash = RandomSessionTokens.hash(token.expose());
    assert_eq!(RandomSessionTokens.hash(token.expose()), hash);
    assert!(!hash.as_str().contains(token.expose()));
    let other = RandomSessionTokens.generate().unwrap();
    assert_ne!(RandomSessionTokens.hash(other.expose()), hash);
}
