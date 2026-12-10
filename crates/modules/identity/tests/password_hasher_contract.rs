//! The fake password hasher of the tests honours the contract of its port,
//! so the scenarios that use it say something about the real one.

use ceiba_identity::testing::FakePasswordHasher;
use ceiba_identity::testing::password_hasher_contract as contract;

#[test]
fn the_hash_does_not_contain_the_password() {
    contract::the_hash_does_not_contain_the_password(&FakePasswordHasher);
}

#[test]
fn the_right_password_verifies() {
    contract::the_right_password_verifies(&FakePasswordHasher);
}

#[test]
fn a_wrong_password_does_not_verify() {
    contract::a_wrong_password_does_not_verify(&FakePasswordHasher);
}

#[test]
fn each_password_verifies_only_against_its_own_hash() {
    contract::each_password_verifies_only_against_its_own_hash(&FakePasswordHasher);
}

#[test]
fn an_unreadable_hash_is_an_error() {
    contract::an_unreadable_hash_is_an_error(&FakePasswordHasher);
}
