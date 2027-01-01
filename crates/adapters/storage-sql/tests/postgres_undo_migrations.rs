//! Undoing migrations on PostgreSQL: each one with a script
//! (`0054_member_departure`, `0053_ownership_transfer`, `0052_board_mode`, `0051_column_limit`, `0050_board_columns`, `0049_project_activity`, `0048_saved_filters`, `0047_project_rules`, `0046_versions`, `0045_project_template`, `0044_attachment`, `0043_ai_provider`, `0042_project_plugin_off`, `0041_issue_dependency`, `0040_ai`, `0039_email`, `0038_github`, `0037_access_token`, `0036_notification`, `0035_plugin_choice`, `0034_project_keys`,
//! `0033_ordered_dates`, `0032_local_account`, `0031_issue_closed_sprint`,
//! `0030_issue_sprint`,
//! `0029_issue_rank`, `0028_one_active_sprint`, `0027_sprints`,
//! `0026_write_budget`, `0025_issue_watchers_history`, `0024_issue_comments`,
//! `0023_issue_deleted`, `0022_issue_writer`, then `0021_issue_fields`)
//! leaves the schema of the release before it, that release opens the
//! database again, the issues stay (without the fields of E4-2), and the
//! current release migrates it again when it connects. Like the other
//! PostgreSQL tests, it needs `CEIBA_TEST_POSTGRES_URL`; without it, it is
//! skipped with a notice.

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
const ISSUE_DELETED: i64 = 23;
const ISSUE_COMMENTS: i64 = 24;
const ISSUE_WATCHERS_HISTORY: i64 = 25;
const WRITE_BUDGET: i64 = 26;
const SPRINTS: i64 = 27;
const ONE_ACTIVE_SPRINT: i64 = 28;
const ISSUE_RANK: i64 = 29;
const ISSUE_SPRINT: i64 = 30;
const ISSUE_CLOSED_SPRINT: i64 = 31;
const LOCAL_ACCOUNT: i64 = 32;
const ORDERED_DATES: i64 = 33;
const PROJECT_KEYS: i64 = 34;
const PLUGIN_CHOICE: i64 = 35;
const NOTIFICATION: i64 = 36;
const ACCESS_TOKEN: i64 = 37;
const GITHUB: i64 = 38;
const EMAIL: i64 = 39;
const AI: i64 = 40;
const ISSUE_DEPENDENCY: i64 = 41;
const PROJECT_PLUGIN_OFF: i64 = 42;
const AI_PROVIDER: i64 = 43;
const ATTACHMENT: i64 = 44;
const PROJECT_TEMPLATE: i64 = 45;
const VERSIONS: i64 = 46;
const PROJECT_RULES: i64 = 47;
const SAVED_FILTERS: i64 = 48;
const PROJECT_ACTIVITY: i64 = 49;
const BOARD_COLUMNS: i64 = 50;
const COLUMN_LIMIT: i64 = 51;
const BOARD_MODE: i64 = 52;
const OWNERSHIP_TRANSFER: i64 = 53;
const MEMBER_DEPARTURE: i64 = 54;
/// The migrations with a script that undoes them, the latest first.
const UNDOABLE: [i64; 34] = [
    MEMBER_DEPARTURE,
    OWNERSHIP_TRANSFER,
    BOARD_MODE,
    COLUMN_LIMIT,
    BOARD_COLUMNS,
    PROJECT_ACTIVITY,
    SAVED_FILTERS,
    PROJECT_RULES,
    VERSIONS,
    PROJECT_TEMPLATE,
    ATTACHMENT,
    AI_PROVIDER,
    PROJECT_PLUGIN_OFF,
    ISSUE_DEPENDENCY,
    AI,
    EMAIL,
    GITHUB,
    ACCESS_TOKEN,
    NOTIFICATION,
    PLUGIN_CHOICE,
    PROJECT_KEYS,
    ORDERED_DATES,
    LOCAL_ACCOUNT,
    ISSUE_CLOSED_SPRINT,
    ISSUE_SPRINT,
    ISSUE_RANK,
    ONE_ACTIVE_SPRINT,
    SPRINTS,
    WRITE_BUDGET,
    ISSUE_WATCHERS_HISTORY,
    ISSUE_COMMENTS,
    ISSUE_DELETED,
    ISSUE_WRITER,
    ISSUE_FIELDS,
];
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

/// Drops the database of a test once its checks are done, so repeated runs
/// leave nothing behind. Its pools must be closed.
async fn drop_database(url: &str) {
    let name = PgConnectOptions::from_str(url)
        .unwrap()
        .get_database()
        .unwrap()
        .to_owned();
    let admin_url = std::env::var("CEIBA_TEST_POSTGRES_URL").unwrap();
    let admin = PgPool::connect(&admin_url).await.unwrap();
    // The name was generated by `fresh_database`, never taken from outside.
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {name} WITH (FORCE)")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

/// A new pool on the database of a test.
async fn reopen(url: &str) -> PgPool {
    PgPool::connect(url).await.unwrap()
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

// Undoing refuses while any other connection is open on the database, so
// each test closes its own pool before undoing and opens another after.

#[tokio::test(flavor = "multi_thread")]
async fn each_undone_migration_leaves_the_schema_of_the_release_before() {
    let Some((pool, url)) = fresh_database("undone").await else {
        return;
    };
    pool.close().await;
    PostgresStorage::connect(&url).await.unwrap().close().await;
    for version in UNDOABLE {
        PostgresStorage::undo_migration(&url, version)
            .await
            .unwrap();
        let Some((before, before_url)) = fresh_database("before").await else {
            return;
        };
        release_before_migration(version)
            .run(&before)
            .await
            .unwrap();
        let undone = reopen(&url).await;
        assert_eq!(
            schema(&undone).await,
            schema(&before).await,
            "after undoing {version}"
        );
        assert_eq!(latest(&undone).await, version - 1);
        undone.close().await;
        before.close().await;
        drop_database(&before_url).await;
    }
    drop_database(&url).await;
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
              due_date, rank)
         VALUES ($1::uuid, $2::uuid, $3::uuid, 1, 'task', 'Publicar la aplicación', $4::uuid,
                 $5::uuid, 2, $6::timestamptz, $6::timestamptz, $5::uuid, 'high', 5,
                 '2026-12-01', '2026-12-31', '0000000001i')",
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
    pool.close().await;

    undo_all(&url).await;

    // The release before E4-2 refuses a database with a migration it does
    // not know; this one it opens.
    let pool = reopen(&url).await;
    release_before().run(&pool).await.unwrap();
    let title: String = sqlx::query_scalar("SELECT title FROM issue WHERE id = $1::uuid")
        .bind(ISSUE)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "Publicar la aplicación");

    // The current release migrates it again: the fields come back empty.
    PostgresStorage::connect(&url).await.unwrap().close().await;
    assert_eq!(latest(&pool).await, MEMBER_DEPARTURE);
    let priority: Option<String> =
        sqlx::query_scalar("SELECT priority FROM issue WHERE id = $1::uuid")
            .bind(ISSUE)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(priority, None);
    pool.close().await;
    drop_database(&url).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_latest_migration_with_a_script_is_undone() {
    let Some((pool, url)) = fresh_database("undo").await else {
        return;
    };
    pool.close().await;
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
            latest: MEMBER_DEPARTURE
        })
    );
    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, VERSIONS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_TEMPLATE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ATTACHMENT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI_PROVIDER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI).await.unwrap();
    PostgresStorage::undo_migration(&url, EMAIL).await.unwrap();
    PostgresStorage::undo_migration(&url, GITHUB).await.unwrap();
    PostgresStorage::undo_migration(&url, ACCESS_TOKEN)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, NOTIFICATION)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PLUGIN_CHOICE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_KEYS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ORDERED_DATES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, LOCAL_ACCOUNT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_RANK)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SPRINTS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, WRITE_BUDGET)
        .await
        .unwrap();
    assert_eq!(
        PostgresStorage::undo_migration(&url, WRITE_BUDGET).await,
        Err(UndoMigrationError::NotApplied {
            version: WRITE_BUDGET
        })
    );
    drop_database(&url).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_undone_while_anything_uses_the_database() {
    let Some((other, url)) = fresh_database("undo").await else {
        return;
    };
    PostgresStorage::connect(&url).await.unwrap().close().await;
    // Any other connection, not only a server: here, a plain pool, as an
    // older server or a console would have.
    sqlx::query("SELECT 1").execute(&other).await.unwrap();
    match PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE).await {
        Err(UndoMigrationError::InUse { connections }) => assert!(connections > 0),
        result => panic!("expected the database in use, got {result:?}"),
    }
    other.close().await;
    // A server connected to the database, as `ceiba-server` connects.
    let server = PostgresStorage::connect(&url).await.unwrap();
    match PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE).await {
        Err(UndoMigrationError::InUse { connections }) => assert!(connections > 0),
        result => panic!("expected the database in use, got {result:?}"),
    }
    server.close().await;
    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, VERSIONS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_TEMPLATE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ATTACHMENT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI_PROVIDER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI).await.unwrap();
    PostgresStorage::undo_migration(&url, EMAIL).await.unwrap();
    PostgresStorage::undo_migration(&url, GITHUB).await.unwrap();
    PostgresStorage::undo_migration(&url, ACCESS_TOKEN)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, NOTIFICATION)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PLUGIN_CHOICE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_KEYS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ORDERED_DATES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, LOCAL_ACCOUNT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_RANK)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SPRINTS)
        .await
        .unwrap();
    let pool = reopen(&url).await;
    assert_eq!(latest(&pool).await, WRITE_BUDGET);
    pool.close().await;
    drop_database(&url).await;
}

/// Undoing `0023_issue_deleted` drops the deleted issues and their labels,
/// which the release before would show as alive, and keeps the others
/// (D48).
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_deletions_drops_the_deleted_issues() {
    let Some((pool, url)) = fresh_database("undo").await else {
        return;
    };
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let deleted = new_id().to_string();
    for (id, number, deleted_at) in [(ISSUE.to_owned(), 1, None), (deleted.clone(), 2, Some(AT))] {
        sqlx::query(
            "INSERT INTO issue
                 (id, project_id, organization_id, number, type, title, status_id,
                  reporter_id, revision, created_at, updated_at, deleted_at, rank)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, 'task', 'Tarea', $5::uuid, $6::uuid, 1,
                     $7::timestamptz, $7::timestamptz, $8::timestamptz, $9)",
        )
        .bind(&id)
        .bind(ISSUE)
        .bind(ISSUE)
        .bind(number)
        .bind(ISSUE)
        .bind(ISSUE)
        .bind(AT)
        .bind(deleted_at)
        .bind(format!("{number:010}i"))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO issue_label (issue_id, label) VALUES ($1::uuid, $2)")
            .bind(&id)
            .bind(format!("etiqueta-{number}"))
            .execute(&pool)
            .await
            .unwrap();
    }
    pool.close().await;

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, VERSIONS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_TEMPLATE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ATTACHMENT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI_PROVIDER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI).await.unwrap();
    PostgresStorage::undo_migration(&url, EMAIL).await.unwrap();
    PostgresStorage::undo_migration(&url, GITHUB).await.unwrap();
    PostgresStorage::undo_migration(&url, ACCESS_TOKEN)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, NOTIFICATION)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PLUGIN_CHOICE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_KEYS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ORDERED_DATES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, LOCAL_ACCOUNT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();

    PostgresStorage::undo_migration(&url, ISSUE_SPRINT)
        .await
        .unwrap();

    PostgresStorage::undo_migration(&url, ISSUE_RANK)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SPRINTS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, WRITE_BUDGET)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_WATCHERS_HISTORY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_COMMENTS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_DELETED)
        .await
        .unwrap();

    let pool = reopen(&url).await;
    let ids: Vec<String> = sqlx::query_scalar("SELECT id::text FROM issue ORDER BY number")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ids, [ISSUE]);
    let labels: Vec<String> = sqlx::query_scalar("SELECT label FROM issue_label")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(labels, ["etiqueta-1"]);
    pool.close().await;
    drop_database(&url).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_watchers_and_migrating_again_brings_them_back() {
    let Some((pool, url)) = fresh_database("rewatch").await else {
        return;
    };
    PostgresStorage::connect(&url).await.unwrap().close().await;
    sqlx::query(
        "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, status_id,
              reporter_id, revision, created_at, updated_at, rank)
         VALUES ($1::uuid, $1::uuid, $1::uuid, 1, 'task', 'Tarea', $1::uuid, $1::uuid, 1,
                 $2::timestamptz, $2::timestamptz, '0000000001i')",
    )
    .bind(ISSUE)
    .bind(AT)
    .execute(&pool)
    .await
    .unwrap();
    let ana = new_id().to_string();
    let luis = new_id().to_string();
    let later = "2026-11-20T11:00:00.000Z";
    // Ana watches; Luis watches and stops; someone watched an issue that
    // no longer exists.
    for (kind, issue, account, at) in [
        ("IssueWatched", ISSUE.to_owned(), &ana, AT),
        ("IssueWatched", ISSUE.to_owned(), &luis, AT),
        ("IssueUnwatched", ISSUE.to_owned(), &luis, later),
        ("IssueWatched", new_id().to_string(), &ana, AT),
    ] {
        let payload = serde_json::json!({
            "organization_id": ISSUE,
            "project_id": ISSUE,
            "issue_id": issue,
            "account_id": account,
        });
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
             VALUES ($1::uuid, $2, $3::jsonb, $4::timestamptz, $4::timestamptz, $4::timestamptz)",
        )
        .bind(new_id().to_string())
        .bind(kind)
        .bind(payload.to_string())
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
    }
    pool.close().await;

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, VERSIONS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_TEMPLATE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ATTACHMENT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI_PROVIDER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI).await.unwrap();
    PostgresStorage::undo_migration(&url, EMAIL).await.unwrap();
    PostgresStorage::undo_migration(&url, GITHUB).await.unwrap();
    PostgresStorage::undo_migration(&url, ACCESS_TOKEN)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, NOTIFICATION)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PLUGIN_CHOICE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_KEYS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ORDERED_DATES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, LOCAL_ACCOUNT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();

    PostgresStorage::undo_migration(&url, ISSUE_SPRINT)
        .await
        .unwrap();

    PostgresStorage::undo_migration(&url, ISSUE_RANK)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SPRINTS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, WRITE_BUDGET)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ISSUE_WATCHERS_HISTORY)
        .await
        .unwrap();
    PostgresStorage::connect(&url).await.unwrap().close().await;

    let pool = reopen(&url).await;
    let watchers: Vec<(String, String)> =
        sqlx::query_as("SELECT issue_id::text, account_id::text FROM watcher")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(watchers, [(ISSUE.to_owned(), ana)]);
    pool.close().await;
    drop_database(&url).await;
}

/// A start after its end is refused by the storage itself, in an issue and
/// in a sprint, when it is inserted and when it is changed
/// (`0033_ordered_dates`, D67).
#[tokio::test(flavor = "multi_thread")]
async fn dates_in_reverse_order_are_refused() {
    let Some((pool, url)) = fresh_database("dates").await else {
        return;
    };
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let issue = "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, status_id, reporter_id,
              revision, created_at, updated_at, start_date, due_date, rank)
         VALUES ($1::uuid, $1::uuid, $1::uuid, 1, 'task', 'Tarea', $1::uuid, $1::uuid, 1, $2::timestamptz, $2::timestamptz, $3::date, $4::date,
                 '0000000001i')";
    let sprint = "INSERT INTO sprint
             (id, organization_id, project_id, name, start_date, end_date, state, revision,
              created_at, updated_at)
         VALUES ($1::uuid, $1::uuid, $1::uuid, 'Sprint 1', $3::date, $4::date, 'planned', 1, $2::timestamptz, $2::timestamptz)";
    let early = "2026-12-01";
    let late = "2026-12-31";
    for (insert, change, constraint) in [
        (
            issue,
            "UPDATE issue SET start_date = '2027-01-01'",
            "issue_dates_ordered",
        ),
        (
            sprint,
            "UPDATE sprint SET end_date = '2026-11-30'",
            "sprint_dates_ordered",
        ),
    ] {
        let row = |start: &'static str, end: &'static str| {
            sqlx::query(insert)
                .bind(ISSUE)
                .bind(AT)
                .bind(start)
                .bind(end)
                .execute(&pool)
        };
        let reversed = row(late, early).await.unwrap_err().to_string();
        assert!(reversed.contains(constraint), "{reversed}");
        row(early, late).await.unwrap();
        let reversed = sqlx::query(change)
            .execute(&pool)
            .await
            .unwrap_err()
            .to_string();
        assert!(reversed.contains(constraint), "{reversed}");
    }
    pool.close().await;
    drop_database(&url).await;
}

/// The release before D84 does not know the version of an issue, nor the
/// one before D78 what blocks it: the entries of each field are put aside
/// when its migration is undone, and come back when it is migrated again.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_dependencies_and_the_versions_puts_their_history_aside() {
    let Some((pool, url)) = fresh_database("undo_dependencies").await else {
        return;
    };
    pool.close().await;
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let fields = async || -> Vec<String> {
        let pool = PgPool::connect(&url).await.unwrap();
        let fields = sqlx::query_scalar(
            "SELECT payload ->> 'field' FROM change_event
             WHERE kind = 'IssueFieldChanged' ORDER BY id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        pool.close().await;
        fields
    };
    let pool = PgPool::connect(&url).await.unwrap();
    for field in ["blocked_by", "title", "version"] {
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
             VALUES (CASE $1 WHEN 'title' THEN '0193a9a0-0000-7000-8000-0000000000e2'::uuid
                             WHEN 'version' THEN '0193a9a0-0000-7000-8000-0000000000e3'::uuid
                             ELSE '0193a9a0-0000-7000-8000-0000000000e1'::uuid END,
                     'IssueFieldChanged', jsonb_build_object('field', $1::text), now(), now(), now())",
        )
        .bind(field)
        .execute(&pool)
        .await
        .unwrap();
    }
    pool.close().await;

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, VERSIONS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_TEMPLATE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ATTACHMENT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI_PROVIDER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    assert_eq!(fields().await, ["blocked_by", "title"]);
    PostgresStorage::undo_migration(&url, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    assert_eq!(fields().await, ["title"]);
    PostgresStorage::connect(&url).await.unwrap().close().await;
    assert_eq!(fields().await, ["blocked_by", "title", "version"]);
    drop_database(&url).await;
}

/// The release before E14-8 only knows Claude: it must not show it the key
/// of another provider.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_providers_keeps_only_the_keys_of_claude() {
    let Some((pool, url)) = fresh_database("undo_providers").await else {
        return;
    };
    pool.close().await;
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let pool = PgPool::connect(&url).await.unwrap();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, credential_version, active,
                              created_at, updated_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000a1', 'ana', 'x', 1, true, now(), now())",
    )
    .execute(&pool)
    .await
    .unwrap();
    for (number, provider) in [(1, "claude"), (2, "deepseek")] {
        let id = format!("0193a9a0-0000-7000-8000-0000000000b{number}");
        sqlx::query(
            "INSERT INTO organization (id, name, team_code, created_at, updated_at)
             VALUES ($1::uuid, $2, $2, now(), now())",
        )
        .bind(&id)
        .bind(provider)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ai_connection
                 (organization_id, api_key, provider, model, connected_by, connected_at)
             VALUES ($1::uuid, $2, $2, 'best', '0193a9a0-0000-7000-8000-0000000000a1', now())",
        )
        .bind(&id)
        .bind(provider)
        .execute(&pool)
        .await
        .unwrap();
    }
    pool.close().await;

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, VERSIONS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_TEMPLATE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, ATTACHMENT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, AI_PROVIDER)
        .await
        .unwrap();
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let pool = PgPool::connect(&url).await.unwrap();
    let kept: Vec<(String, String)> = sqlx::query_as("SELECT api_key, provider FROM ai_connection")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(kept, [("claude".to_owned(), "claude".to_owned())]);
    pool.close().await;
    drop_database(&url).await;
}

/// The release before E2-7 only knows Scrum: the projects of the other
/// templates stay, with what refers to them, and it can read them and the
/// events of their creation.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_templates_keeps_the_projects() {
    let Some((pool, url)) = fresh_database("undo_templates").await else {
        return;
    };
    pool.close().await;
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let pool = PgPool::connect(&url).await.unwrap();
    for statement in [
        "INSERT INTO organization (id, name, team_code, created_at, updated_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000b1', 'Ceiba', 'K7QM2XRD9TFA', now(), now())",
        "INSERT INTO project (id, organization_id, key, name, template, code, revision,
                              members_revision, created_at, updated_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000c1', '0193a9a0-0000-7000-8000-0000000000b1',
                 'SOP', 'Soporte', 'bugs', 'H4NP7WQC3MXE', 1, 1, now(), now())",
        "INSERT INTO project_plugin_off (project_id, plugin)
         VALUES ('0193a9a0-0000-7000-8000-0000000000c1', 'mcp')",
        "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000e1', 'ProjectCreated',
                 '{\"template\": \"bugs\", \"key\": \"SOP\"}', now(), now(), now())",
    ] {
        sqlx::query(statement).execute(&pool).await.unwrap();
    }
    pool.close().await;

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, VERSIONS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_TEMPLATE)
        .await
        .unwrap();
    let pool = PgPool::connect(&url).await.unwrap();
    let kept: (String, String, String, String) = sqlx::query_as(
        "SELECT p.template, o.plugin, e.payload ->> 'template', e.payload ->> 'key'
         FROM project p JOIN project_plugin_off o ON o.project_id = p.id
         CROSS JOIN change_event e",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let kept = [kept.0, kept.1, kept.2, kept.3];
    assert_eq!(kept, ["scrum", "mcp", "scrum", "SOP"]);
    pool.close().await;
    PostgresStorage::connect(&url).await.unwrap().close().await;
    drop_database(&url).await;
}

/// The release before E2-6 admits one active sprint in each project: the
/// oldest one stays, and the others go back to planned. The rules are lost.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_rules_leaves_one_active_sprint() {
    const PROJECT: &str = "0193a9a0-0000-7000-8000-0000000000d1";
    const OTHER: &str = "0193a9a0-0000-7000-8000-0000000000d2";
    let Some((fresh, url)) = fresh_database("undo").await else {
        return;
    };
    fresh.close().await;
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let before = sqlx::PgPool::connect(&url).await.unwrap();
    for (id, project, state, created_at) in [
        (
            "0193a9a0-0000-7000-8000-000000000003",
            PROJECT,
            "active",
            "2026-11-20T10:00:00.000Z",
        ),
        (
            "0193a9a0-0000-7000-8000-000000000001",
            PROJECT,
            "active",
            "2026-11-21T10:00:00.000Z",
        ),
        (
            "0193a9a0-0000-7000-8000-000000000002",
            PROJECT,
            "active",
            "2026-11-21T10:00:00.000Z",
        ),
        (
            "0193a9a0-0000-7000-8000-000000000004",
            PROJECT,
            "closed",
            "2026-11-01T10:00:00.000Z",
        ),
        (
            "0193a9a0-0000-7000-8000-000000000005",
            OTHER,
            "active",
            "2026-11-22T10:00:00.000Z",
        ),
    ] {
        sqlx::query(
            "INSERT INTO sprint (id, organization_id, project_id, name, state, revision,
                                 created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $2::uuid, 'Sprint', $3, 2, $4::timestamptz, $4::timestamptz)",
        )
        .bind(id)
        .bind(project)
        .bind(state)
        .bind(created_at)
        .execute(&before)
        .await
        .unwrap();
    }
    before.close().await;

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_MODE)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, COLUMN_LIMIT)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, BOARD_COLUMNS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_ACTIVITY)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, SAVED_FILTERS)
        .await
        .unwrap();
    PostgresStorage::undo_migration(&url, PROJECT_RULES)
        .await
        .unwrap();

    let after = sqlx::PgPool::connect(&url).await.unwrap();
    let sprints =
        "SELECT substr(id::text, 36) || ' ' || state || ' ' || revision FROM sprint ORDER BY id";
    let kept: Vec<String> = sqlx::query_scalar(sprints).fetch_all(&after).await.unwrap();
    assert_eq!(
        kept,
        [
            "1 planned 3",
            "2 planned 3",
            "3 active 2",
            "4 closed 2",
            "5 active 2"
        ]
    );
    let start = "UPDATE sprint SET state = 'active' WHERE state = 'planned'";
    assert!(sqlx::query(start).execute(&after).await.is_err());
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_name = 'project' AND column_name IN
             ('parallel_sprints', 'delete_with_subtasks', 'release_with_open_issues')",
    )
    .fetch_all(&after)
    .await
    .unwrap();
    assert!(columns.is_empty(), "{columns:?}");
    after.close().await;
    // The release before admits one active sprint, and this one, again,
    // several.
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let again = sqlx::PgPool::connect(&url).await.unwrap();
    sqlx::query(start).execute(&again).await.unwrap();
    again.close().await;
    drop_database(&url).await;
}

/// Undoing the departures (`0054_member_departure`, E18-9) keeps whoever had
/// left out: the release before only knows of expelled members.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_departures_leaves_outside_whoever_had_left() {
    let Some((fresh, url)) = fresh_database("undo").await else {
        return;
    };
    fresh.close().await;
    PostgresStorage::connect(&url).await.unwrap().close().await;
    let before = sqlx::PgPool::connect(&url).await.unwrap();
    for statement in [
        "INSERT INTO account (id, username, email, password_hash, credential_version, active,
                              created_at, updated_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000a1', 'ana', 'ana@ejemplo.com', 'hash', 1,
                 true, now(), now())",
        "INSERT INTO organization (id, name, team_code, created_at, updated_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000b1', 'Ceiba', 'K7QM2XRD9TFA', now(), now())",
        "INSERT INTO organization_member
             (organization_id, account_id, role, revision, created_at, updated_at, left_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000b1', '0193a9a0-0000-7000-8000-0000000000a1',
                 'member', 2, now(), now(), now())",
    ] {
        sqlx::query(statement).execute(&before).await.unwrap();
    }
    // Nobody is expelled and gone at once.
    let both = sqlx::query("UPDATE organization_member SET expelled_at = now()")
        .execute(&before)
        .await;
    assert!(both.is_err());
    before.close().await;

    PostgresStorage::undo_migration(&url, MEMBER_DEPARTURE)
        .await
        .unwrap();

    let after = sqlx::PgPool::connect(&url).await.unwrap();
    let outside: bool =
        sqlx::query_scalar("SELECT expelled_at IS NOT NULL FROM organization_member")
            .fetch_one(&after)
            .await
            .unwrap();
    assert!(outside);
    after.close().await;
    drop_database(&url).await;
}
