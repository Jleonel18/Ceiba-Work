//! The migration `0052_board_mode` rebuilds the table of the workflows on
//! SQLite to admit the continuous board (E5-3, D100), and its undo leaves
//! every project by sprints. Neither loses a workflow, a status or a column.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use ceiba_kernel::Id;
use ceiba_storage_sql::sqlite::SqliteStorage;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;

const BEFORE_MODE: i64 = 51;
const BOARD_MODE: i64 = 52;
const OWNERSHIP_TRANSFER: i64 = 53;
const MEMBER_DEPARTURE: i64 = 54;
const AT: &str = "2026-12-29T10:00:00.000Z";

fn new_id() -> Id {
    Id::new_v7(ceiba_kernel::Timestamp::parse_rfc3339(AT).unwrap())
}

async fn pool(path: &Path) -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);
    SqlitePool::connect_with(options).await.unwrap()
}

/// Every row of the three tables, as one text each.
async fn rows(path: &Path) -> Vec<String> {
    let pool = pool(path).await;
    let rows = sqlx::query_scalar(
        "SELECT concat_ws(' ', 'workflow', project_id, organization_id, default_done,
                          board_mode, revision, created_at, updated_at) FROM workflow
         UNION ALL
         SELECT concat_ws(' ', 'status', id, project_id, name, category, position,
                          board_column) FROM status
         UNION ALL
         SELECT concat_ws(' ', 'column', project_id, position, name, wip_limit) FROM board_column
         ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let broken: Vec<(String,)> = sqlx::query_as("SELECT \"table\" FROM pragma_foreign_key_check")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(broken.is_empty(), "{broken:?}");
    pool.close().await;
    rows
}

#[tokio::test(flavor = "multi_thread")]
async fn the_workflows_survive_the_new_board_mode_and_its_undo() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let before = pool(&path).await;
    sqlx::migrate!("migrations/sqlite")
        .run_to(BEFORE_MODE, &before)
        .await
        .unwrap();
    let project = new_id().to_string();
    let status = new_id().to_string();
    sqlx::query(
        "INSERT INTO workflow
             (project_id, organization_id, default_done, board_mode, revision, created_at,
              updated_at)
         VALUES (?1, ?2, ?3, 'sprint', 4, ?4, ?4)",
    )
    .bind(&project)
    .bind(new_id().to_string())
    .bind(&status)
    .bind(AT)
    .execute(&before)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO status (id, project_id, name, category, position, board_column)
         VALUES (?1, ?2, 'Hecho', 'done', 0, 0)",
    )
    .bind(&status)
    .bind(&project)
    .execute(&before)
    .await
    .unwrap();
    sqlx::query("INSERT INTO board_column (project_id, position, wip_limit) VALUES (?1, 0, 7)")
        .bind(&project)
        .execute(&before)
        .await
        .unwrap();
    before.close().await;
    let stored = rows(&path).await;
    assert_eq!(stored.len(), 3);

    SqliteStorage::open(&path).await.unwrap().close().await;
    assert_eq!(rows(&path).await, stored);
    let admitting = pool(&path).await;
    sqlx::query("UPDATE workflow SET board_mode = 'kanban'")
        .execute(&admitting)
        .await
        .unwrap();
    // The references are still enforced: a status needs its workflow.
    let orphan = sqlx::query("DELETE FROM workflow")
        .execute(&admitting)
        .await;
    assert!(orphan.is_err());
    admitting.close().await;

    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    assert_eq!(rows(&path).await, stored);
    let refusing = pool(&path).await;
    assert!(
        sqlx::query("UPDATE workflow SET board_mode = 'kanban'")
            .execute(&refusing)
            .await
            .is_err()
    );
    refusing.close().await;

    // And migrating again, with rows in the table to rebuild.
    SqliteStorage::open(&path).await.unwrap().close().await;
    assert_eq!(rows(&path).await, stored);
}
