//! The backups of the desktop (E13-4, D70), without a window.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use ceiba_desktop::backups::{OpenError, Workspace};
use ceiba_storage_sql::sqlite::SqliteBackupError;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;

async fn run(database: &Path, sql: &'static str) {
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(database))
        .await
        .unwrap();
    sqlx::raw_sql(sql).execute(&pool).await.unwrap();
    pool.close().await;
}

async fn organizations(database: &Path) -> i64 {
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(database))
        .await
        .unwrap();
    let count = sqlx::query_scalar("SELECT count(*) FROM organization")
        .fetch_one(&pool)
        .await
        .unwrap();
    pool.close().await;
    count
}

const FOUND: &str =
    "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
    VALUES ('a', 'a', 'a', 1, '2026-12-22T10:00:00.000Z', '2026-12-22T10:00:00.000Z')";

fn names(workspace: &Workspace) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(workspace.backups())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_backup_comes_back_the_next_time_it_opens() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let database = dir.path().join("ceiba.db");
    let workspace = Workspace::new(dir.path().to_owned());
    let storage = workspace.open().await.unwrap();
    // A new workspace has nothing to back up before an upgrade.
    assert!(names(&workspace).is_empty());

    let file = elsewhere.path().join("mine.backup.db");
    workspace.save(&file).await.unwrap();
    // Saying that it may be replaced replaces it.
    workspace.save(&file).await.unwrap();
    run(&database, FOUND).await;
    workspace.prepare_restore(&file).await.unwrap();
    assert_eq!(organizations(&database).await, 1);
    storage.close().await;

    workspace.open().await.unwrap().close().await;
    assert_eq!(organizations(&database).await, 0);
    let kept = names(&workspace);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].starts_with("ceiba-before-restore-"), "{kept:?}");
    assert_eq!(organizations(&workspace.backups().join(&kept[0])).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_folder_of_the_database_is_not_a_place_for_backups() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = Workspace::new(dir.path().to_owned());
    let storage = workspace.open().await.unwrap();
    let database = dir.path().join("ceiba.db");
    let refused = workspace.save(&database).await;
    assert!(
        matches!(refused, Err(SqliteBackupError::Io(_))),
        "{refused:?}"
    );
    assert!(workspace.prepare_restore(&database).await.is_err());
    storage.close().await;
    workspace.open().await.unwrap().close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upgrade_backs_up_first_and_keeps_only_the_last_one() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("ceiba.db");
    let workspace = Workspace::new(dir.path().to_owned());
    workspace.open().await.unwrap().close().await;
    run(&database, FOUND).await;
    let old = workspace
        .backups()
        .join("ceiba-before-upgrade-20250101T000000Z.backup.db");
    fs::write(&old, "").unwrap();
    // As the release before 0035 left it.
    run(
        &database,
        include_str!(
            "../../../crates/adapters/storage-sql/rollbacks/sqlite/0035_plugin_choice.sql"
        ),
    )
    .await;
    run(&database, "DELETE FROM _sqlx_migrations WHERE version = 35").await;

    workspace.open().await.unwrap().close().await;
    let kept = names(&workspace);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].starts_with("ceiba-before-upgrade-"), "{kept:?}");
    assert!(!old.exists());
    assert_eq!(organizations(&workspace.backups().join(&kept[0])).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn damaged_data_is_told_and_a_backup_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("ceiba.db");
    let workspace = Workspace::new(dir.path().to_owned());
    workspace.open().await.unwrap().close().await;
    let file = workspace.backups().join("mine.backup.db");
    workspace.save(&file).await.unwrap();
    fs::write(&database, "damaged").unwrap();

    let refused = workspace.open().await;
    assert!(matches!(refused, Err(OpenError::Data(_))));
    workspace.prepare_restore(&file).await.unwrap();
    workspace.open().await.unwrap().close().await;
    assert_eq!(organizations(&database).await, 0);
}
