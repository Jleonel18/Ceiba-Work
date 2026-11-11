//! The SQLite account repository honours the contract of its port: the same
//! cases the in-memory repository passes in `ceiba-identity`.

#![allow(clippy::unwrap_used)]

use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_storage_sql::sqlite::SqliteStorage;
use tempfile::TempDir;

/// A fresh database file in a directory that is deleted when dropped.
async fn storage() -> (TempDir, SqliteStorage) {
    let directory = tempfile::tempdir().unwrap();
    let storage = SqliteStorage::open(&directory.path().join("ceiba.db"))
        .await
        .unwrap();
    (directory, storage)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_repository_has_no_accounts() {
    let (_directory, storage) = storage().await;
    contract::an_empty_repository_has_no_accounts(&storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_username_with_all_its_data() {
    let (_directory, storage) = storage().await;
    contract::a_saved_account_is_found_by_username_with_all_its_data(&storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_first_saves_into_an_empty_repository() {
    let (_directory, storage) = storage().await;
    contract::save_first_saves_into_an_empty_repository(&storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_first_refuses_when_an_account_exists() {
    let (_directory, storage) = storage().await;
    contract::save_first_refuses_when_an_account_exists(&storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_save_first_saves_exactly_one() {
    let (_directory, storage) = storage().await;
    contract::simultaneous_save_first_saves_exactly_one(&storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_a_username_taken_by_another_account() {
    let (_directory, storage) = storage().await;
    contract::save_refuses_a_username_taken_by_another_account(&storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_saves_of_one_username_save_exactly_one() {
    let (_directory, storage) = storage().await;
    contract::simultaneous_saves_of_one_username_save_exactly_one(&storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_the_same_account_again_updates_it() {
    let (_directory, storage) = storage().await;
    contract::saving_the_same_account_again_updates_it(&storage.accounts()).await;
}
