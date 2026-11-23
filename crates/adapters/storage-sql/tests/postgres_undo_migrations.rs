//! Undoing migrations on PostgreSQL: each one with a script
//! (`0022_issue_writer`, then `0021_issue_fields`) leaves the schema of the
//! release before it, that release opens the database again, the issues
//! stay (without the fields of E4-2), and the current release migrates it
//! again when it connects. Like the other PostgreSQL tests, it
//! needs `CEIBA_TEST_POSTGRES_URL`; without it, it is skipped with a notice.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::str::FromStr;

use ceiba_kernel::Id;
use ceiba_storage_sql::UndoMigrationError;
use ceiba_storage_sql::postgres::PostgresStorage;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, ConnectOptions as _, PgPool, Row as _};

const ISSUE_FIELDS: i64 = 21;
const ISSUE_WRITER: i64 = 22;
/// The migrations with a script that undoes them, the latest first.
const UNDOABLE: [i64; 2] = [ISSUE_WRITER, ISSUE_FIELDS];
const AT: &str = "2026-11-20T10:00:00.000Z";
const ISSUE: &str = "0193a9a0-0000-7000-8000-000000000001";

fn new_id() -> Id {
    Id::new_v7(ceiba_kernel::Timestamp::parse_rfc3339(AT).unwrap())
}

/// The migrator of the release before E4-2: every migration up to 0020.
fn release_before() -> Migrator {
    release_before_migration(ISSUE_FIELDS)
}

/// The migrator of the release before `version`: every migration before it.
fn release_before_migration(version: i64) -> Migrator {
    Migrator::with_migrations(
        sqlx::migrate!("migrations/postgres")
            .iter()
            .filter(|migration| migration.version < version)
            .cloned()
            .collect(),
    )
}

/// A new, empty database, and its URL.
async fn fresh_database(prefix: &str) -> Option<(PgPool, String)> {
    let Ok(admin_url) = std::env::var("CEIBA_TEST_POSTGRES_URL") else {
        eprintln!("skipped: set CEIBA_TEST_POSTGRES_URL to run the PostgreSQL tests");
        return None;
    };
    let admin_options = PgConnectOptions::from_str(&admin_url).unwrap();
    let admin = PgPool::connect_with(admin_options.clone()).await.unwrap();
    // The name is generated here, never taken from outside.
    let name = format!("ceiba_{prefix}_{}", new_id().to_string().replace('-', ""));
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    // Only the database changes: the host, a Unix socket included, stays.
    let options = admin_options.database(&name);
    let url = options.to_url_lossy().to_string();
    Some((PgPool::connect_with(options).await.unwrap(), url))
}

/// Every column, index and constraint of the tables, without the table of
/// the migrations: what the release before E4-2 relies on.
async fn schema(pool: &PgPool) -> Vec<String> {
    let mut schema: Vec<String> = sqlx::query(
        "SELECT table_name, column_name, data_type, is_nullable,
                COALESCE(column_default, '') AS column_default
         FROM information_schema.columns
         WHERE table_schema = 'public' AND table_name <> '_sqlx_migrations'
         ORDER BY table_name, column_name",
    )
    .fetch_all(pool)
    .await
    .unwrap()
    .iter()
    .map(|row| {
        format!(
            "column {}.{} {} nullable={} default={}",
            row.get::<String, _>("table_name"),
            row.get::<String, _>("column_name"),
            row.get::<String, _>("data_type"),
            row.get::<String, _>("is_nullable"),
            row.get::<String, _>("column_default"),
        )
    })
    .collect();
    schema.extend(
        sqlx::query(
            "SELECT indexdef FROM pg_indexes
             WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'
             ORDER BY indexname",
        )
        .fetch_all(pool)
        .await
        .unwrap()
        .iter()
        .map(|row| format!("index {}", row.get::<String, _>("indexdef"))),
    );
    schema.extend(
        sqlx::query(
            "SELECT c.conrelid::regclass::text AS table_name, c.conname,
                    pg_get_constraintdef(c.oid) AS definition
             FROM pg_constraint c
             JOIN pg_namespace n ON n.oid = c.connamespace
             WHERE n.nspname = 'public' AND c.conrelid::regclass::text <> '_sqlx_migrations'
             ORDER BY 1, 2",
        )
        .fetch_all(pool)
        .await
        .unwrap()
        .iter()
        .map(|row| {
            format!(
                "constraint {}.{} {}",
                row.get::<String, _>("table_name"),
                row.get::<String, _>("conname"),
                row.get::<String, _>("definition"),
            )
        }),
    );
    schema
}

async fn latest(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Undoes every migration with a script, the latest first.
async fn undo_all(url: &str) {
    for version in UNDOABLE {
        PostgresStorage::undo_migration(url, version).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_undone_migration_leaves_the_schema_of_the_release_before() {
    let Some((undone, url)) = fresh_database("undone").await else {
        return;
    };
    PostgresStorage::connect(&url).await.unwrap().close().await;
    for version in UNDOABLE {
        PostgresStorage::undo_migration(&url, version)
            .await
            .unwrap();
        let Some((before, _)) = fresh_database("before").await else {
            return;
        };
        release_before_migration(version)
            .run(&before)
            .await
            .unwrap();
        assert_eq!(
            schema(&undone).await,
            schema(&before).await,
            "after undoing {version}"
        );
        assert_eq!(latest(&undone).await, version - 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_release_before_opens_it_and_the_issues_stay() {
    let Some((pool, url)) = fresh_database("undo").await else {
        return;
    };
    PostgresStorage::connect(&url).await.unwrap().close().await;
    sqlx::query(
        "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, status_id, reporter_id,
              revision, created_at, updated_at, assignee_id, priority, points, start_date,
              due_date)
         VALUES ($1::uuid, $2::uuid, $3::uuid, 1, 'task', 'Publicar la aplicación', $4::uuid,
                 $5::uuid, 2, $6::timestamptz, $6::timestamptz, $5::uuid, 'high', 5,
                 '2026-12-01', '2026-12-31')",
    )
    .bind(ISSUE)
    .bind(new_id().to_string())
    .bind(new_id().to_string())
    .bind(new_id().to_string())
    .bind(new_id().to_string())
    .bind(AT)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO issue_label (issue_id, label) VALUES ($1::uuid, 'backend')")
        .bind(ISSUE)
        .execute(&pool)
        .await
        .unwrap();

    undo_all(&url).await;

    // The release before E4-2 refuses a database with a migration it does
    // not know; this one it opens.
    release_before().run(&pool).await.unwrap();
    let title: String = sqlx::query_scalar("SELECT title FROM issue WHERE id = $1::uuid")
        .bind(ISSUE)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "Publicar la aplicación");

    // The current release migrates it again: the fields come back empty.
    PostgresStorage::connect(&url).await.unwrap().close().await;
    assert_eq!(latest(&pool).await, ISSUE_WRITER);
    let priority: Option<String> =
        sqlx::query_scalar("SELECT priority FROM issue WHERE id = $1::uuid")
            .bind(ISSUE)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(priority, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_latest_migration_with_a_script_is_undone() {
    let Some((_, url)) = fresh_database("undo").await else {
        return;
    };
    PostgresStorage::connect(&url).await.unwrap().close().await;

    assert_eq!(
        PostgresStorage::undo_migration(&url, ISSUE_FIELDS - 1).await,
        Err(UndoMigrationError::NotUndoable {
            version: ISSUE_FIELDS - 1
        })
    );
    assert_eq!(
        PostgresStorage::undo_migration(&url, ISSUE_FIELDS).await,
        Err(UndoMigrationError::NotTheLatest {
            version: ISSUE_FIELDS,
            latest: ISSUE_WRITER
        })
    );
    PostgresStorage::undo_migration(&url, ISSUE_WRITER)
        .await
        .unwrap();
    assert_eq!(
        PostgresStorage::undo_migration(&url, ISSUE_WRITER).await,
        Err(UndoMigrationError::NotApplied {
            version: ISSUE_WRITER
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_undone_while_a_server_uses_the_database() {
    let Some((pool, url)) = fresh_database("undo").await else {
        return;
    };
    // A server connected to the database, as `ceiba-server` connects.
    let server = PostgresStorage::connect(&url).await.unwrap();
    // Its pool keeps at least the connection it migrated with.
    match PostgresStorage::undo_migration(&url, ISSUE_WRITER).await {
        Err(UndoMigrationError::InUse { connections }) => assert!(connections > 0),
        other => panic!("expected the database in use, got {other:?}"),
    }
    assert_eq!(latest(&pool).await, ISSUE_WRITER);
    server.close().await;
    PostgresStorage::undo_migration(&url, ISSUE_WRITER)
        .await
        .unwrap();
    assert_eq!(latest(&pool).await, ISSUE_FIELDS);
}
