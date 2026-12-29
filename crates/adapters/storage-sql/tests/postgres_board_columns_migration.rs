//! The migration `0050_board_columns` gives the projects that already
//! existed one column per status on PostgreSQL (E5-5, D98). Like the other
//! PostgreSQL tests, it needs `CEIBA_TEST_POSTGRES_URL`; without it, it is
//! skipped with a notice.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::str::FromStr;

use ceiba_kernel::Id;
use ceiba_storage_sql::postgres::PostgresStorage;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::ProjectId;
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, ConnectOptions as _, PgPool};

const BEFORE_COLUMNS: i64 = 49;
const AT: &str = "2026-11-20T10:00:00.000Z";

fn new_id() -> Id {
    Id::new_v7(ceiba_kernel::Timestamp::parse_rfc3339(AT).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn each_status_of_an_existing_project_gets_its_own_column() {
    let Ok(admin_url) = std::env::var("CEIBA_TEST_POSTGRES_URL") else {
        eprintln!("skipped: set CEIBA_TEST_POSTGRES_URL to run the PostgreSQL tests");
        return;
    };
    let admin_options = PgConnectOptions::from_str(&admin_url).unwrap();
    let admin = PgPool::connect_with(admin_options.clone()).await.unwrap();
    // The name is generated here, never taken from outside.
    let name = format!("ceiba_columns_{}", new_id().to_string().replace('-', ""));
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    // Only the database changes: the host, a Unix socket included, stays.
    let options = admin_options.database(&name);
    let pool = PgPool::connect_with(options.clone()).await.unwrap();
    // The storage connects by URL.
    let url = options.to_url_lossy().to_string();
    sqlx::migrate!("migrations/postgres")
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
         VALUES ($1::uuid, $2::uuid, $3::uuid, 'sprint', 1, $4::timestamptz, $4::timestamptz)",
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
             VALUES ($1::uuid, $2::uuid, $3, $4, $5)",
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

    let storage = PostgresStorage::connect(&url).await.unwrap();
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
    let pool = PgPool::connect_with(options).await.unwrap();
    sqlx::query("UPDATE status SET board_column = 0")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let storage = PostgresStorage::connect(&url).await.unwrap();
    assert!(
        storage
            .workflows()
            .find(ProjectId::new(project))
            .await
            .is_err()
    );
    storage.close().await;
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
}
