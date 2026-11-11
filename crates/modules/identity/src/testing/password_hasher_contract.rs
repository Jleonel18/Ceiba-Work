//! Contract of [`PasswordHasher`]: what every adapter must do. The fake
//! hasher of the tests and Argon2id both pass it.

use crate::application::ports::PasswordHasher;
use crate::domain::{Password, PasswordHash};

fn password(text: &str) -> Password {
    Password::new(text).unwrap()
}

pub fn the_hash_does_not_contain_the_password<H: PasswordHasher>(hasher: &H) {
    let hash = hasher.hash(&password("Clave-de-Ana")).unwrap();
    assert!(!hash.as_str().contains("Clave-de-Ana"), "{}", hash.as_str());
}

pub fn the_right_password_verifies<H: PasswordHasher>(hasher: &H) {
    let hash = hasher.hash(&password("Clave-de-Ana")).unwrap();
    assert!(hasher.verify("Clave-de-Ana", &hash).unwrap());
}

pub fn a_wrong_password_does_not_verify<H: PasswordHasher>(hasher: &H) {
    let hash = hasher.hash(&password("Clave-de-Ana")).unwrap();
    for wrong in [
        "Clave-de-Luis",
        "clave-de-ana",
        "Clave-de-Ana ",
        "Clave-de-An",
        "",
    ] {
        assert!(!hasher.verify(wrong, &hash).unwrap(), "{wrong:?}");
    }
}

pub fn each_password_verifies_only_against_its_own_hash<H: PasswordHasher>(hasher: &H) {
    let ana = hasher.hash(&password("Clave-de-Ana")).unwrap();
    let luis = hasher.hash(&password("Clave-de-Luis")).unwrap();
    assert!(!hasher.verify("Clave-de-Ana", &luis).unwrap());
    assert!(!hasher.verify("Clave-de-Luis", &ana).unwrap());
}

/// A stored value that is not a hash of this adapter is an error, not a
/// wrong password: it means the data is damaged.
pub fn an_unreadable_hash_is_an_error<H: PasswordHasher>(hasher: &H) {
    let damaged = PasswordHash::new("not a hash");
    assert!(hasher.verify("Clave-de-Ana", &damaged).is_err());
}
