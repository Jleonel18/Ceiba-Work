//! Argon2id honours the contract of the password hasher port, and hashes the
//! way the project decided (decision D20).

#![allow(clippy::unwrap_used)]

use ceiba_identity::application::ports::PasswordHasher;
use ceiba_identity::domain::{Password, PasswordHash};
use ceiba_identity::testing::password_hasher_contract as contract;
use ceiba_security::Argon2idPasswordHasher;

fn hasher() -> Argon2idPasswordHasher {
    Argon2idPasswordHasher::default()
}

fn hash(text: &str) -> PasswordHash {
    hasher().hash(&Password::new(text).unwrap()).unwrap()
}

#[test]
fn the_hash_does_not_contain_the_password() {
    contract::the_hash_does_not_contain_the_password(&hasher());
}

#[test]
fn the_right_password_verifies() {
    contract::the_right_password_verifies(&hasher());
}

#[test]
fn a_wrong_password_does_not_verify() {
    contract::a_wrong_password_does_not_verify(&hasher());
}

#[test]
fn each_password_verifies_only_against_its_own_hash() {
    contract::each_password_verifies_only_against_its_own_hash(&hasher());
}

#[test]
fn an_unreadable_hash_is_an_error() {
    contract::an_unreadable_hash_is_an_error(&hasher());
}

/// The algorithm, its version and its parameters travel inside the hash
/// (PHC format), so they can be raised later without breaking old hashes.
#[test]
fn hashes_are_argon2id_with_the_recommended_parameters() {
    let stored = hash("Clave-de-Ana");
    assert!(
        stored
            .as_str()
            .starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "{}",
        stored.as_str()
    );
}

/// A random salt per hash: two people with the same password get different
/// hashes, so one cracked hash does not reveal the other.
#[test]
fn the_same_password_gives_a_different_hash_each_time() {
    let first = hash("Clave-de-Ana");
    let second = hash("Clave-de-Ana");
    assert_ne!(first, second);
    assert!(hasher().verify("Clave-de-Ana", &first).unwrap());
    assert!(hasher().verify("Clave-de-Ana", &second).unwrap());
}

/// A hash made with other parameters, for example before they were raised,
/// still verifies: the parameters are read from the hash itself.
#[test]
fn a_hash_with_other_parameters_still_verifies() {
    use argon2::password_hash::PasswordHasher as _;
    use argon2::password_hash::phc::PasswordHash as PhcString;
    use argon2::{Algorithm, Argon2, Params, Version};

    let weaker = Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(8 * 1024, 1, 1, None).unwrap(),
    );
    let older: PhcString = weaker.hash_password(b"Clave-de-Ana").unwrap();
    let older = PasswordHash::new(older.to_string());
    assert!(
        older.as_str().contains("m=8192,t=1,p=1"),
        "{}",
        older.as_str()
    );

    assert!(hasher().verify("Clave-de-Ana", &older).unwrap());
    assert!(!hasher().verify("Clave-de-Luis", &older).unwrap());
}

/// Damaged data is an error, never taken for a wrong password: a hash with
/// a valid shape but an unknown algorithm, and one cut short.
#[test]
fn a_damaged_hash_is_an_error_not_a_wrong_password() {
    let stored = hash("Clave-de-Ana");
    let unknown_algorithm = PasswordHash::new(stored.as_str().replace("argon2id", "scrypt"));
    let cut_short = PasswordHash::new(&stored.as_str()[..20]);
    for damaged in [unknown_algorithm, cut_short] {
        assert!(
            hasher().verify("Clave-de-Ana", &damaged).is_err(),
            "{}",
            damaged.as_str()
        );
    }
}
