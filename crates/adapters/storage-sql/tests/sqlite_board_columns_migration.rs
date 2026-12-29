//! The migration `0050_board_columns` gives the projects that already
//! existed one column per status on SQLite (E5-5, D98).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_kernel::Id;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::ProjectId;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;

const BEFORE_COLUMNS: i64 = 49;
const AT: &str = "2026-11-20T10:00:00.000Z";

fn new_id() -> Id {
    Id::new_v7(ceiba_kernel::Timestamp::parse_rfc3339(AT).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn each_status_of_an_existing_project_gets_its_own_column() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    sqlx::migrate!("migrations/sqlite")
        .run_to(BEFORE_COLUMNS, &pool)
        .await
        .unwrap();
    let project = new_id();
    let statuses = [
        (new_id(), "Por hacer", "to_do"),
        (new_id(), "En curso", "in_progress"),
        (new_id(), "Hecho", "done"),
    ];
    sqlx::query(
        "INSERT INTO workflow
             (project_id, organization_id, default_done, board_mode, revision, created_at,
              updated_at)
         VALUES (?1, ?2, ?3, 'sprint', 1, ?4, ?4)",
    )
    .bind(project.to_string())
    .bind(new_id().to_string())
    .bind(statuses[2].0.to_string())
    .bind(AT)
    .execute(&pool)
    .await
    .unwrap();
    // Stored out of order: the column follows the position, not the row.
    for position in [2_usize, 0, 1] {
        let (id, name, category) = statuses[position];
        sqlx::query(
            "INSERT INTO status (id, project_id, name, category, position)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(id.to_string())
        .bind(project.to_string())
        .bind(name)
        .bind(category)
        .bind(i64::try_from(position).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    }
    pool.close().await;

    let storage = SqliteStorage::open(&path).await.unwrap();
    let workflow = storage
        .workflows()
        .find(ProjectId::new(project))
        .await
        .unwrap()
        .unwrap();
    let board: Vec<(String, usize)> = workflow
        .board()
        .columns
        .iter()
        .map(|column| (column.name.as_str().to_owned(), column.statuses.len()))
        .collect();
    let expected: Vec<(String, usize)> = statuses
        .iter()
        .map(|(_, name, _)| ((*name).to_owned(), 1))
        .collect();
    assert_eq!(board, expected);
    storage.close().await;

    // Columns that do not match the statuses are a storage error.
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    sqlx::query("UPDATE status SET board_column = 0")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let storage = SqliteStorage::open(&path).await.unwrap();
    assert!(
        storage
            .workflows()
            .find(ProjectId::new(project))
            .await
            .is_err()
    );
    storage.close().await;
}
