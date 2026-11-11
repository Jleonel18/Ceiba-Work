//! Behaviour of the SQLite database file itself.

#![allow(clippy::unwrap_used)]

use ceiba_identity::application::ports::{AccountRepository, SaveOutcome};
use ceiba_identity::domain::{Account, AccountId, PasswordHash, ServerRole, Username};
use ceiba_kernel::{Id, Timestamp};
use ceiba_storage_sql::sqlite::SqliteStorage;

fn ana() -> Account {
    let (account, _event) = Account::register(
        AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
        Username::new("ana").unwrap(),
        PasswordHash::new("hash-of-ana"),
        ServerRole::Admin,
        Timestamp::UNIX_EPOCH,
    );
    account
}

#[tokio::test(flavor = "multi_thread")]
async fn data_survives_closing_and_reopening_the_database() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let ana = ana();

    let storage = SqliteStorage::open(&path).await.unwrap();
    assert_eq!(
        storage.accounts().save(&ana).await.unwrap(),
        SaveOutcome::Saved
    );
    storage.close().await;

    // Reopening applies no migration twice and finds the account.
    let storage = SqliteStorage::open(&path).await.unwrap();
    let found = storage
        .accounts()
        .find_by_username(ana.username())
        .await
        .unwrap();
    assert_eq!(found.map(|account| account.id()), Some(ana.id()));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn the_database_file_is_private_to_its_owner() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let storage = SqliteStorage::open(&path).await.unwrap();
    storage.accounts().save(&ana()).await.unwrap();

    for entry in std::fs::read_dir(directory.path()).unwrap() {
        let entry = entry.unwrap();
        let mode = entry.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{:?}", entry.file_name());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn opening_fails_when_the_folder_does_not_exist() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing").join("ceiba.db");
    assert!(SqliteStorage::open(&path).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_with_a_newer_schema_is_refused() {
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;

    // Pretend a newer version of the app already migrated this database.
    let pool = SqlitePoolOptions::new()
        .connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99990101000000, 'from the future', 1, x'00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    assert!(SqliteStorage::open(&path).await.is_err());
}
