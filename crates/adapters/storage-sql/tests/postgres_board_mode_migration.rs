//! The migration `0052_board_mode` admits the continuous board on PostgreSQL
//! (E5-3, D100), and its undo leaves every project by sprints. Neither loses
//! a workflow, a status or a column. Like the other PostgreSQL tests, it needs
//! `CEIBA_TEST_POSTGRES_URL`; without it, it is skipped with a notice.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::str::FromStr;

use ceiba_kernel::Id;
use ceiba_storage_sql::postgres::PostgresStorage;
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, ConnectOptions as _, PgPool};

const BEFORE_MODE: i64 = 51;
const BOARD_MODE: i64 = 52;
const OWNERSHIP_TRANSFER: i64 = 53;
const MEMBER_DEPARTURE: i64 = 54;
const AT: &str = "2026-12-29T10:00:00.000Z";

fn new_id() -> Id {
    Id::new_v7(ceiba_kernel::Timestamp::parse_rfc3339(AT).unwrap())
}

/// Every row of the three tables, as one text each. The pool is closed: an
/// undo needs the database to itself.
async fn rows(options: &PgConnectOptions) -> Vec<String> {
    let pool = PgPool::connect_with(options.clone()).await.unwrap();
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
    pool.close().await;
    rows
}

/// Whether a workflow may be stored as continuous; it is left so if it may.
async fn set_kanban(options: &PgConnectOptions) -> bool {
    let pool = PgPool::connect_with(options.clone()).await.unwrap();
    let set = sqlx::query("UPDATE workflow SET board_mode = 'kanban'")
        .execute(&pool)
        .await
        .is_ok();
    pool.close().await;
    set
}

#[tokio::test(flavor = "multi_thread")]
async fn the_workflows_survive_the_new_board_mode_and_its_undo() {
    let Ok(admin_url) = std::env::var("CEIBA_TEST_POSTGRES_URL") else {
        eprintln!("skipped: set CEIBA_TEST_POSTGRES_URL to run the PostgreSQL tests");
        return;
    };
    let admin_options = PgConnectOptions::from_str(&admin_url).unwrap();
    let admin = PgPool::connect_with(admin_options.clone()).await.unwrap();
    // The name is generated here, never taken from outside.
    let name = format!("ceiba_mode_{}", new_id().to_string().replace('-', ""));
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    // Only the database changes: the host, a Unix socket included, stays.
    let options = admin_options.database(&name);
    let url = options.to_url_lossy().to_string();
    let before = PgPool::connect_with(options.clone()).await.unwrap();
    sqlx::migrate!("migrations/postgres")
        .run_to(BEFORE_MODE, &before)
        .await
        .unwrap();
    let project = new_id().to_string();
    let status = new_id().to_string();
    sqlx::query(
        "INSERT INTO workflow
             (project_id, organization_id, default_done, board_mode, revision, created_at,
              updated_at)
         VALUES ($1::uuid, $2::uuid, $3::uuid, 'sprint', 4, $4::timestamptz, $4::timestamptz)",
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
         VALUES ($1::uuid, $2::uuid, 'Hecho', 'done', 0, 0)",
    )
    .bind(&status)
    .bind(&project)
    .execute(&before)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO board_column (project_id, position, wip_limit) VALUES ($1::uuid, 0, 7)",
    )
    .bind(&project)
    .execute(&before)
    .await
    .unwrap();
    before.close().await;
    let stored = rows(&options).await;
    assert_eq!(stored.len(), 3);

    PostgresStorage::connect(&url).await.unwrap().close().await;
    assert_eq!(rows(&options).await, stored);
    assert!(set_kanban(&options).await);

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    assert_eq!(rows(&options).await, stored);
    assert!(!set_kanban(&options).await);

    // And migrating again, with rows in the table.
    PostgresStorage::connect(&url).await.unwrap().close().await;
    assert_eq!(rows(&options).await, stored);
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
}
