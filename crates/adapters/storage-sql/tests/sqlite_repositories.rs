//! The SQLite repositories honour the contracts of their ports: the same
//! cases the in-memory repositories pass in `ceiba-identity`.

#![allow(clippy::unwrap_used)]

use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_identity::testing::password_reset_repository_contract as reset_contract;
use ceiba_identity::testing::session_repository_contract as session_contract;
use ceiba_kernel::Id;
use ceiba_storage_sql::sqlite::SqliteStorage;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

/// A fresh database file in a directory that is deleted when dropped.
struct TestDatabase {
    directory: TempDir,
    storage: SqliteStorage,
}

impl TestDatabase {
    async fn create() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let storage = SqliteStorage::open(&directory.path().join("ceiba.db"))
            .await
            .unwrap();
        Self { directory, storage }
    }

    /// Reads the stored events straight from the file, behind the adapter's
    /// back.
    fn stored_event_ids(&self) -> impl AsyncFn() -> Vec<Id> {
        let path = self.directory.path().join("ceiba.db");
        async move || {
            let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
                .await
                .unwrap();
            let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM change_event")
                .fetch_all(&pool)
                .await
                .unwrap();
            pool.close().await;
            ids.iter().map(|id| id.parse().unwrap()).collect()
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_repository_has_no_accounts() {
    let database = TestDatabase::create().await;
    contract::an_empty_repository_has_no_accounts(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_username_with_all_its_data() {
    let database = TestDatabase::create().await;
    contract::a_saved_account_is_found_by_username_with_all_its_data(&database.storage.accounts())
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_first_saves_into_an_empty_repository() {
    let database = TestDatabase::create().await;
    contract::save_first_saves_into_an_empty_repository(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_first_refuses_when_an_account_exists() {
    let database = TestDatabase::create().await;
    contract::save_first_refuses_when_an_account_exists(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_save_first_saves_exactly_one() {
    let database = TestDatabase::create().await;
    contract::simultaneous_save_first_saves_exactly_one(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_a_username_taken_by_another_account() {
    let database = TestDatabase::create().await;
    contract::save_refuses_a_username_taken_by_another_account(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_saves_of_one_username_save_exactly_one() {
    let database = TestDatabase::create().await;
    contract::simultaneous_saves_of_one_username_save_exactly_one(&database.storage.accounts())
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_the_same_account_again_updates_it() {
    let database = TestDatabase::create().await;
    contract::saving_the_same_account_again_updates_it(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_password_is_stored_with_its_event() {
    let database = TestDatabase::create().await;
    contract::a_changed_password_is_stored_with_its_event(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_read_before_a_password_change_does_not_overwrite_it() {
    let database = TestDatabase::create().await;
    contract::a_copy_read_before_a_password_change_does_not_overwrite_it(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_password_changes_save_exactly_one() {
    let database = TestDatabase::create().await;
    contract::simultaneous_password_changes_save_exactly_one(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_events_are_stored_with_the_account() {
    let database = TestDatabase::create().await;
    contract::the_events_are_stored_with_the_account(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_save_stores_no_event() {
    let database = TestDatabase::create().await;
    contract::a_refused_save_stores_no_event(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_that_cannot_be_stored_leaves_no_account() {
    let database = TestDatabase::create().await;
    contract::an_event_that_cannot_be_stored_leaves_no_account(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn every_account_is_listed() {
    let database = TestDatabase::create().await;
    contract::every_account_is_listed(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_an_email_taken_by_another_account() {
    let database = TestDatabase::create().await;
    contract::save_refuses_an_email_taken_by_another_account(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_taken_username_is_reported_before_a_taken_email() {
    let database = TestDatabase::create().await;
    contract::a_taken_username_is_reported_before_a_taken_email(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_id() {
    let database = TestDatabase::create().await;
    contract::a_saved_account_is_found_by_id(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_team_code_is_stored_with_the_first_account() {
    let database = TestDatabase::create().await;
    contract::the_team_code_is_stored_with_the_first_account(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_a_saved_session_is_found_by_token_hash_and_by_id() {
    let database = TestDatabase::create().await;
    session_contract::a_saved_session_is_found_by_token_hash_and_by_id(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_unknown_session_is_not_found() {
    let database = TestDatabase::create().await;
    session_contract::an_unknown_session_is_not_found(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_sessions_are_listed_by_account() {
    let database = TestDatabase::create().await;
    session_contract::sessions_are_listed_by_account(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_saving_a_session_again_updates_it() {
    let database = TestDatabase::create().await;
    session_contract::saving_a_session_again_updates_it(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_older_copy_never_lowers_the_credential_version() {
    let database = TestDatabase::create().await;
    session_contract::an_older_copy_never_lowers_the_credential_version(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_two_sessions_never_share_a_token_hash() {
    let database = TestDatabase::create().await;
    session_contract::two_sessions_never_share_a_token_hash(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_the_events_are_stored_with_the_session() {
    let database = TestDatabase::create().await;
    session_contract::the_events_are_stored_with_the_session(
        &database.storage.sessions(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_event_that_cannot_be_stored_leaves_the_session_as_it_was() {
    let database = TestDatabase::create().await;
    session_contract::an_event_that_cannot_be_stored_leaves_the_session_as_it_was(
        &database.storage.sessions(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_a_revoked_session_is_never_overwritten_by_an_older_copy() {
    let database = TestDatabase::create().await;
    session_contract::a_revoked_session_is_never_overwritten_by_an_older_copy(
        &database.storage.sessions(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_saved_code_is_found_by_token_hash_with_all_its_data() {
    let database = TestDatabase::create().await;
    reset_contract::a_saved_code_is_found_by_token_hash_with_all_its_data(
        &database.storage.password_resets(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_using_a_code_is_stored_and_final() {
    let database = TestDatabase::create().await;
    reset_contract::using_a_code_is_stored_and_final(
        &database.storage.password_resets(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_two_codes_never_share_a_token_hash() {
    let database = TestDatabase::create().await;
    reset_contract::two_codes_never_share_a_token_hash(
        &database.storage.password_resets(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_the_events_are_stored_with_the_code() {
    let database = TestDatabase::create().await;
    reset_contract::the_events_are_stored_with_the_code(
        &database.storage.password_resets(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}
