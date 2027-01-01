//! Undoing migrations on SQLite: each one with a script (`0054_member_departure`, `0053_ownership_transfer`, `0052_board_mode`, `0051_column_limit`, `0050_board_columns`, `0049_project_activity`, `0048_saved_filters`, `0047_project_rules`, `0046_versions`, `0045_project_template`, `0044_attachment`, `0043_ai_provider`, `0042_project_plugin_off`, `0041_issue_dependency`, `0040_ai`, `0039_email`, `0038_github`, `0037_access_token`, `0036_notification`, `0035_plugin_choice`, `0034_project_keys`,
//! `0033_ordered_dates`, `0032_local_account`,
//! `0031_issue_closed_sprint`,
//! `0030_issue_sprint`,
//! `0029_issue_rank`,
//! `0028_one_active_sprint`, `0027_sprints`, `0026_write_budget`,
//! `0025_issue_watchers_history`, `0024_issue_comments`, `0023_issue_deleted`,
//! `0022_issue_writer`, then `0021_issue_fields`) leaves the schema of the
//! release before it, that release opens the database again, the issues stay
//! (without the fields of E4-2), and the current release migrates it again
//! when it opens it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use ceiba_storage_sql::UndoMigrationError;
use ceiba_storage_sql::sqlite::SqliteStorage;
use sqlx::migrate::Migrator;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Row as _, SqlitePool};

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

fn migrations() -> Migrator {
    sqlx::migrate!("migrations/sqlite")
}

/// The migrator of the release before E4-2: every migration up to 0020.
fn release_before() -> Migrator {
    release_before_migration(ISSUE_FIELDS)
}

/// The migrator of the release before `version`: every migration before it.
fn release_before_migration(version: i64) -> Migrator {
    Migrator::with_migrations(
        migrations()
            .iter()
            .filter(|migration| migration.version < version)
            .cloned()
            .collect(),
    )
}

async fn pool(path: &Path) -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);
    SqlitePool::connect_with(options).await.unwrap()
}

/// Every table and index with its columns, generated ones too
/// (`pragma_table_xinfo`), without the table of the
/// migrations: what the release before E4-2 relies on.
async fn schema(pool: &SqlitePool) -> Vec<String> {
    let mut schema = Vec::new();
    let objects = sqlx::query(
        "SELECT type, name, tbl_name FROM sqlite_master
         WHERE name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations'
         ORDER BY type, name",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    for object in objects {
        let kind: String = object.get("type");
        let name: String = object.get("name");
        schema.push(format!(
            "{kind} {name} on {}",
            object.get::<String, _>("tbl_name")
        ));
        if kind == "table" {
            let columns = sqlx::query(
                "SELECT name, type, \"notnull\", pk, hidden FROM pragma_table_xinfo(?1)",
            )
            .bind(&name)
            .fetch_all(pool)
            .await
            .unwrap();
            for column in columns {
                schema.push(format!(
                    "  {} {} notnull={} pk={} hidden={}",
                    column.get::<String, _>("name"),
                    column.get::<String, _>("type"),
                    column.get::<i64, _>("notnull"),
                    column.get::<i64, _>("pk"),
                    column.get::<i64, _>("hidden"),
                ));
            }
        }
    }
    schema
}

async fn latest(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// An issue with every field of E4-2 set, and a label.
async fn issue_with_fields(pool: &SqlitePool) {
    sqlx::query(
        "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, status_id, reporter_id,
              revision, created_at, updated_at, assignee_id, priority, points, start_date,
              due_date, rank)
         VALUES (?1, ?2, ?3, 1, 'task', 'Publicar la aplicación', ?4, ?5, 2, ?6, ?6, ?5,
                 'high', 5, '2026-12-01', '2026-12-31', '0000000001i')",
    )
    .bind(ISSUE)
    .bind("0193a9a0-0000-7000-8000-000000000002")
    .bind("0193a9a0-0000-7000-8000-000000000003")
    .bind("0193a9a0-0000-7000-8000-000000000004")
    .bind("0193a9a0-0000-7000-8000-000000000005")
    .bind(AT)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO issue_label (issue_id, label) VALUES (?1, 'backend')")
        .bind(ISSUE)
        .execute(pool)
        .await
        .unwrap();
}

/// Undoes every migration with a script, the latest first.
async fn undo_all(path: &Path) {
    for version in UNDOABLE {
        SqliteStorage::undo_migration(path, version).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_undone_migration_leaves_the_schema_of_the_release_before() {
    let directory = tempfile::tempdir().unwrap();
    let undone = directory.path().join("undone.db");
    SqliteStorage::open(&undone).await.unwrap().close().await;
    for version in UNDOABLE {
        SqliteStorage::undo_migration(&undone, version)
            .await
            .unwrap();
        let before = directory.path().join(format!("before-{version}.db"));
        let before_pool = pool(&before).await;
        release_before_migration(version)
            .run(&before_pool)
            .await
            .unwrap();
        let undone_pool = pool(&undone).await;
        assert_eq!(
            schema(&undone_pool).await,
            schema(&before_pool).await,
            "after undoing {version}"
        );
        assert_eq!(latest(&undone_pool).await, version - 1);
        undone_pool.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn upgrading_to_the_ranks_keeps_the_order_by_number() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let before = pool(&path).await;
    release_before_migration(ISSUE_RANK)
        .run(&before)
        .await
        .unwrap();
    for (number, id) in [
        (1, "0193a9a0-0000-7000-8000-000000000101"),
        (2, "0193a9a0-0000-7000-8000-000000000102"),
        (3, "0193a9a0-0000-7000-8000-000000000103"),
    ] {
        sqlx::query(
            "INSERT INTO issue
                 (id, project_id, organization_id, number, type, title, status_id, reporter_id,
                  revision, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'task', 'Tarea', ?5, ?6, 1, ?7, ?7)",
        )
        .bind(id)
        .bind("0193a9a0-0000-7000-8000-000000000002")
        .bind("0193a9a0-0000-7000-8000-000000000003")
        .bind(number)
        .bind("0193a9a0-0000-7000-8000-000000000004")
        .bind("0193a9a0-0000-7000-8000-000000000005")
        .bind(AT)
        .execute(&before)
        .await
        .unwrap();
    }
    before.close().await;

    // The current release migrates it: the rank of every row is its number,
    // so the order by rank is the order by number (E5-4, D54).
    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = self::pool(&path).await;
    let by_rank: Vec<i64> = sqlx::query_scalar("SELECT number FROM issue ORDER BY rank")
        .fetch_all(&pool)
        .await
        .unwrap();
    let by_number: Vec<i64> = sqlx::query_scalar("SELECT number FROM issue ORDER BY number")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(by_rank, [1, 2, 3]);
    assert_eq!(by_rank, by_number);
    // No row keeps the empty default, which is not a rank.
    let ranks: Vec<String> = sqlx::query_scalar("SELECT rank FROM issue ORDER BY rank")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ranks, ["0000000001i", "0000000002i", "0000000003i"]);
    assert_eq!(latest(&pool).await, MEMBER_DEPARTURE);
    pool.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_release_before_opens_it_and_the_issues_stay() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let issue_pool = pool(&path).await;
    issue_with_fields(&issue_pool).await;
    issue_pool.close().await;

    undo_all(&path).await;

    let pool = pool(&path).await;
    // The release before E4-2 refuses a database with a migration it does
    // not know; this one it opens.
    release_before().run(&pool).await.unwrap();
    let title: String = sqlx::query_scalar("SELECT title FROM issue WHERE id = ?1")
        .bind(ISSUE)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "Publicar la aplicación");
    pool.close().await;

    // The current release migrates it again: the fields come back empty.
    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = self::pool(&path).await;
    assert_eq!(latest(&pool).await, MEMBER_DEPARTURE);
    let priority: Option<String> = sqlx::query_scalar("SELECT priority FROM issue WHERE id = ?1")
        .bind(ISSUE)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(priority, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_latest_migration_with_a_script_is_undone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;

    assert_eq!(
        SqliteStorage::undo_migration(&path, ISSUE_FIELDS - 1).await,
        Err(UndoMigrationError::NotUndoable {
            version: ISSUE_FIELDS - 1
        })
    );
    assert_eq!(
        SqliteStorage::undo_migration(&path, ISSUE_FIELDS).await,
        Err(UndoMigrationError::NotTheLatest {
            version: ISSUE_FIELDS,
            latest: MEMBER_DEPARTURE
        })
    );
    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI_PROVIDER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI).await.unwrap();
    SqliteStorage::undo_migration(&path, EMAIL).await.unwrap();
    SqliteStorage::undo_migration(&path, GITHUB).await.unwrap();
    SqliteStorage::undo_migration(&path, ACCESS_TOKEN)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, NOTIFICATION)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PLUGIN_CHOICE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_KEYS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ORDERED_DATES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, LOCAL_ACCOUNT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_RANK)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SPRINTS).await.unwrap();
    SqliteStorage::undo_migration(&path, WRITE_BUDGET)
        .await
        .unwrap();
    assert_eq!(
        SqliteStorage::undo_migration(&path, WRITE_BUDGET).await,
        Err(UndoMigrationError::NotApplied {
            version: WRITE_BUDGET
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_migration_applied_with_another_content_is_not_undone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI_PROVIDER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI).await.unwrap();
    SqliteStorage::undo_migration(&path, EMAIL).await.unwrap();
    SqliteStorage::undo_migration(&path, GITHUB).await.unwrap();
    SqliteStorage::undo_migration(&path, ACCESS_TOKEN)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, NOTIFICATION)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PLUGIN_CHOICE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_KEYS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ORDERED_DATES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, LOCAL_ACCOUNT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_RANK)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SPRINTS).await.unwrap();
    SqliteStorage::undo_migration(&path, WRITE_BUDGET)
        .await
        .unwrap();
    let pool = pool(&path).await;
    sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00' WHERE version = ?1")
        .bind(ISSUE_WATCHERS_HISTORY)
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    assert_eq!(
        SqliteStorage::undo_migration(&path, ISSUE_WATCHERS_HISTORY).await,
        Err(UndoMigrationError::Unknown {
            version: ISSUE_WATCHERS_HISTORY
        })
    );
    // Nothing changed: the watchers are still there.
    let pool = self::pool(&path).await;
    sqlx::query("SELECT account_id FROM watcher")
        .fetch_all(&pool)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_undone_while_the_app_has_the_file_open() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    // The app, with the database open in WAL.
    let app = SqliteStorage::open(&path).await.unwrap();
    let writing_pool = pool(&path).await;
    issue_with_fields(&writing_pool).await;
    writing_pool.close().await;
    match SqliteStorage::undo_migration(&path, ONE_ACTIVE_SPRINT).await {
        Err(UndoMigrationError::InUse { .. }) => {}
        other => panic!("expected the database in use, got {other:?}"),
    }
    let check = pool(&path).await;
    assert_eq!(latest(&check).await, MEMBER_DEPARTURE);
    check.close().await;
    app.close().await;
    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI_PROVIDER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI).await.unwrap();
    SqliteStorage::undo_migration(&path, EMAIL).await.unwrap();
    SqliteStorage::undo_migration(&path, GITHUB).await.unwrap();
    SqliteStorage::undo_migration(&path, ACCESS_TOKEN)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, NOTIFICATION)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PLUGIN_CHOICE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_KEYS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ORDERED_DATES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, LOCAL_ACCOUNT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_RANK)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SPRINTS).await.unwrap();
    let check = pool(&path).await;
    assert_eq!(latest(&check).await, WRITE_BUDGET);
    // Back in WAL for the app.
    let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&check)
        .await
        .unwrap();
    assert_eq!(mode, "wal");
}

/// Undoing `0023_issue_deleted` drops the deleted issues and their labels,
/// which the release before would show as alive, and keeps the others
/// (D48).
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_deletions_drops_the_deleted_issues() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = pool(&path).await;
    issue_with_fields(&pool).await;
    let deleted = "0193a9a0-0000-7000-8000-000000000009";
    sqlx::query(
        "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, status_id, reporter_id,
              revision, created_at, updated_at, deleted_at, rank)
         SELECT ?1, project_id, organization_id, 2, 'task', 'Eliminada', status_id,
                reporter_id, 1, created_at, updated_at, created_at, '0000000002i'
         FROM issue WHERE id = ?2",
    )
    .bind(deleted)
    .bind(ISSUE)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO issue_label (issue_id, label) VALUES (?1, 'vieja')")
        .bind(deleted)
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI_PROVIDER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI).await.unwrap();
    SqliteStorage::undo_migration(&path, EMAIL).await.unwrap();
    SqliteStorage::undo_migration(&path, GITHUB).await.unwrap();
    SqliteStorage::undo_migration(&path, ACCESS_TOKEN)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, NOTIFICATION)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PLUGIN_CHOICE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_KEYS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ORDERED_DATES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, LOCAL_ACCOUNT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();

    SqliteStorage::undo_migration(&path, ISSUE_SPRINT)
        .await
        .unwrap();

    SqliteStorage::undo_migration(&path, ISSUE_RANK)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SPRINTS).await.unwrap();
    SqliteStorage::undo_migration(&path, WRITE_BUDGET)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_WATCHERS_HISTORY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_COMMENTS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_DELETED)
        .await
        .unwrap();

    let pool = self::pool(&path).await;
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM issue ORDER BY number")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(ids, [ISSUE]);
    let labels: Vec<String> = sqlx::query_scalar("SELECT label FROM issue_label")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(labels, ["backend"]);
}

/// A watch or unwatch event of `ISSUE` (or of `issue`) stored as the
/// repository stores it.
async fn watch_event(
    pool: &SqlitePool,
    id: &str,
    kind: &str,
    issue: &str,
    account: &str,
    at: &str,
) {
    let payload = serde_json::json!({
        "organization_id": "0193a9a0-0000-7000-8000-000000000003",
        "project_id": "0193a9a0-0000-7000-8000-000000000002",
        "issue_id": issue,
        "account_id": account,
    });
    sqlx::query(
        "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4, ?4)",
    )
    .bind(id)
    .bind(kind)
    .bind(payload.to_string())
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_watchers_and_migrating_again_brings_them_back() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = pool(&path).await;
    issue_with_fields(&pool).await;
    let ana = "0193a9a0-0000-7000-8000-0000000000a1";
    let luis = "0193a9a0-0000-7000-8000-0000000000a2";
    let later = "2026-11-20T11:00:00.000Z";
    // Ana watches; Luis watches and stops; someone watched an issue that
    // no longer exists.
    watch_event(
        &pool,
        "0193a9a0-0000-7000-8000-0000000000e1",
        "IssueWatched",
        ISSUE,
        ana,
        AT,
    )
    .await;
    watch_event(
        &pool,
        "0193a9a0-0000-7000-8000-0000000000e2",
        "IssueWatched",
        ISSUE,
        luis,
        AT,
    )
    .await;
    watch_event(
        &pool,
        "0193a9a0-0000-7000-8000-0000000000e3",
        "IssueUnwatched",
        ISSUE,
        luis,
        later,
    )
    .await;
    watch_event(
        &pool,
        "0193a9a0-0000-7000-8000-0000000000e4",
        "IssueWatched",
        "0193a9a0-0000-7000-8000-0000000000ff",
        ana,
        AT,
    )
    .await;
    pool.close().await;

    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI_PROVIDER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI).await.unwrap();
    SqliteStorage::undo_migration(&path, EMAIL).await.unwrap();
    SqliteStorage::undo_migration(&path, GITHUB).await.unwrap();
    SqliteStorage::undo_migration(&path, ACCESS_TOKEN)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, NOTIFICATION)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PLUGIN_CHOICE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_KEYS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ORDERED_DATES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, LOCAL_ACCOUNT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_CLOSED_SPRINT)
        .await
        .unwrap();

    SqliteStorage::undo_migration(&path, ISSUE_SPRINT)
        .await
        .unwrap();

    SqliteStorage::undo_migration(&path, ISSUE_RANK)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ONE_ACTIVE_SPRINT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SPRINTS).await.unwrap();
    SqliteStorage::undo_migration(&path, WRITE_BUDGET)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_WATCHERS_HISTORY)
        .await
        .unwrap();
    SqliteStorage::open(&path).await.unwrap().close().await;

    let pool = self::pool(&path).await;
    let watchers: Vec<(String, String, String)> =
        sqlx::query_as("SELECT issue_id, account_id, created_at FROM watcher")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        watchers,
        [(ISSUE.to_owned(), ana.to_owned(), AT.to_owned())]
    );
}

const ANA: &str = "0193a9a0-0000-7000-8000-0000000000a1";
const ORGANIZATION: &str = "0193a9a0-0000-7000-8000-0000000000b1";

/// An account with its password and its membership of an organization: a
/// row other tables refer to.
async fn account_with_membership(pool: &SqlitePool) {
    sqlx::query(
        "INSERT INTO account (id, username, email, password_hash, credential_version, active,
                              created_at, updated_at)
         VALUES (?1, 'ana', 'ana@ejemplo.com', 'hash', 1, 1, ?2, ?2)",
    )
    .bind(ANA)
    .bind(AT)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO organization (id, name, team_code, created_at, updated_at)
         VALUES (?1, 'Ceiba', 'K7QM2XRD9TFA', ?2, ?2)",
    )
    .bind(ORGANIZATION)
    .bind(AT)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO organization_member
             (organization_id, account_id, role, revision, created_at, updated_at)
         VALUES (?1, ?2, 'owner', 1, ?3, ?3)",
    )
    .bind(ORGANIZATION)
    .bind(ANA)
    .bind(AT)
    .execute(pool)
    .await
    .unwrap();
}

/// Rebuilding the table of the accounts (`0032_local_account`, D63) keeps
/// every account and what refers to it, and the references are enforced
/// again afterwards.
#[tokio::test(flavor = "multi_thread")]
async fn upgrading_to_the_local_account_keeps_the_accounts_and_their_references() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let before = pool(&path).await;
    release_before_migration(LOCAL_ACCOUNT)
        .run(&before)
        .await
        .unwrap();
    account_with_membership(&before).await;
    before.close().await;

    SqliteStorage::open(&path).await.unwrap().close().await;

    let pool = self::pool(&path).await;
    assert_eq!(latest(&pool).await, MEMBER_DEPARTURE);
    let owner: String = sqlx::query_scalar(
        "SELECT a.username FROM organization_member m JOIN account a ON a.id = m.account_id
         WHERE m.organization_id = ?1",
    )
    .bind(ORGANIZATION)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(owner, "ana");
    let broken: Vec<(String,)> = sqlx::query_as("SELECT \"table\" FROM pragma_foreign_key_check")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(broken.is_empty(), "{broken:?}");
    // The references are enforced: a member needs its account.
    let orphan = sqlx::query(
        "INSERT INTO organization_member
             (organization_id, account_id, role, revision, created_at, updated_at)
         VALUES (?1, '0193a9a0-0000-7000-8000-0000000000ff', 'member', 1, ?2, ?2)",
    )
    .bind(ORGANIZATION)
    .bind(AT)
    .execute(&pool)
    .await;
    assert!(orphan.is_err());
    // And an account without a password is accepted.
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, credential_version, active,
                              created_at, updated_at)
         VALUES ('0193a9a0-0000-7000-8000-0000000000a2', 'local', NULL, 1, 1, ?1, ?1)",
    )
    .bind(AT)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
}

/// A database with the local account (a desktop's) cannot go back to the
/// release before `0032_local_account`: nothing changes.
#[tokio::test(flavor = "multi_thread")]
async fn the_local_account_cannot_be_undone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = self::pool(&path).await;
    account_with_membership(&pool).await;
    sqlx::query("UPDATE account SET password_hash = NULL, email = NULL WHERE id = ?1")
        .bind(ANA)
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI_PROVIDER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI).await.unwrap();
    SqliteStorage::undo_migration(&path, EMAIL).await.unwrap();
    SqliteStorage::undo_migration(&path, GITHUB).await.unwrap();
    SqliteStorage::undo_migration(&path, ACCESS_TOKEN)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, NOTIFICATION)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PLUGIN_CHOICE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_KEYS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ORDERED_DATES)
        .await
        .unwrap();
    match SqliteStorage::undo_migration(&path, LOCAL_ACCOUNT).await {
        Err(UndoMigrationError::Storage(_)) => {}
        other => panic!("expected the undo refused, got {other:?}"),
    }

    let pool = self::pool(&path).await;
    assert_eq!(latest(&pool).await, LOCAL_ACCOUNT);
    let members: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM organization_member")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(members, 1);
    let hash: Option<String> = sqlx::query_scalar("SELECT password_hash FROM account")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(hash, None);
    pool.close().await;
}

/// A start after its end is refused by the storage itself, in an issue and
/// in a sprint, when it is inserted and when it is changed
/// (`0033_ordered_dates`, D67).
#[tokio::test(flavor = "multi_thread")]
async fn dates_in_reverse_order_are_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = self::pool(&path).await;
    let issue = "INSERT INTO issue
             (id, project_id, organization_id, number, type, title, status_id, reporter_id,
              revision, created_at, updated_at, start_date, due_date, rank)
         VALUES (?1, ?1, ?1, 1, 'task', 'Tarea', ?1, ?1, 1, ?2, ?2, ?3, ?4,
                 '0000000001i')";
    let sprint = "INSERT INTO sprint
             (id, organization_id, project_id, name, start_date, end_date, state, revision,
              created_at, updated_at)
         VALUES (?1, ?1, ?1, 'Sprint 1', ?3, ?4, 'planned', 1, ?2, ?2)";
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
}

#[tokio::test(flavor = "multi_thread")]
async fn what_happened_before_the_notifications_is_told_to_nobody() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let before = pool(&path).await;
    release_before_migration(NOTIFICATION)
        .run(&before)
        .await
        .unwrap();
    for (id, kind) in [(1, "CommentAdded"), (2, "SprintClosed")] {
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at) \
             VALUES (?1, ?2, '{}', ?3, ?3, ?3)",
        )
        .bind(format!("0193a9a0-0000-7000-8000-00000000000{id}"))
        .bind(kind)
        .bind(AT)
        .execute(&before)
        .await
        .unwrap();
    }
    before.close().await;

    SqliteStorage::open(&path).await.unwrap().close().await;
    let after = pool(&path).await;
    let told: Vec<String> = sqlx::query_scalar(
        "SELECT event_id FROM event_delivery WHERE subscriber = 'notifications.issues'",
    )
    .fetch_all(&after)
    .await
    .unwrap();
    assert_eq!(told, ["0193a9a0-0000-7000-8000-000000000001"]);
    after.close().await;
}

/// The release before D84 does not know the version of an issue, nor the
/// one before D78 what blocks it: the entries of each field are put aside
/// when its migration is undone, and come back when it is migrated again.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_dependencies_and_the_versions_puts_their_history_aside() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = pool(&path).await;
    issue_with_fields(&pool).await;
    for (id, field) in [
        ("0193a9a0-0000-7000-8000-0000000000e1", "blocked_by"),
        ("0193a9a0-0000-7000-8000-0000000000e2", "title"),
        ("0193a9a0-0000-7000-8000-0000000000e3", "version"),
    ] {
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
             VALUES (?1, 'IssueFieldChanged', json_object('field', ?2, 'issue_id', ?4), ?3, ?3, ?3)",
        )
        .bind(id)
        .bind(field)
        .bind(AT)
        .bind(ISSUE)
        .execute(&pool)
        .await
        .unwrap();
    }
    let fields = async |pool: &SqlitePool| -> Vec<String> {
        sqlx::query_scalar(
            "SELECT json_extract(payload, '$.field') FROM change_event
             WHERE kind = 'IssueFieldChanged' ORDER BY id",
        )
        .fetch_all(pool)
        .await
        .unwrap()
    };
    pool.close().await;

    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, AI_PROVIDER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_PLUGIN_OFF)
        .await
        .unwrap();
    let pool = self::pool(&path).await;
    assert_eq!(fields(&pool).await, ["blocked_by", "title"]);
    pool.close().await;
    SqliteStorage::undo_migration(&path, ISSUE_DEPENDENCY)
        .await
        .unwrap();
    let pool = self::pool(&path).await;
    assert_eq!(fields(&pool).await, ["title"]);
    pool.close().await;

    SqliteStorage::open(&path).await.unwrap().close().await;
    let pool = self::pool(&path).await;
    assert_eq!(fields(&pool).await, ["blocked_by", "title", "version"]);
}

/// The release before E14-8 only knows Claude: it must not show it the key
/// of another provider.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_providers_keeps_only_the_keys_of_claude() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let before = pool(&path).await;
    account_with_membership(&before).await;
    let connect = "INSERT INTO ai_connection
             (organization_id, api_key, provider, model, connected_by, connected_at)
         VALUES (?1, ?2, ?2, 'best', ?3, ?4)
         ON CONFLICT (organization_id) DO UPDATE
         SET api_key = excluded.api_key, provider = excluded.provider";
    before.close().await;

    for (provider, stays) in [("claude", 1), ("deepseek", 0)] {
        let before = pool(&path).await;
        sqlx::query(connect)
            .bind(ORGANIZATION)
            .bind(provider)
            .bind(ANA)
            .bind(AT)
            .execute(&before)
            .await
            .unwrap();
        before.close().await;
        SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, BOARD_MODE)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, SAVED_FILTERS)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, PROJECT_RULES)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, VERSIONS)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, ATTACHMENT)
            .await
            .unwrap();
        SqliteStorage::undo_migration(&path, AI_PROVIDER)
            .await
            .unwrap();
        SqliteStorage::open(&path).await.unwrap().close().await;
        let after = pool(&path).await;
        let kept: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM ai_connection WHERE provider = 'claude' AND api_key = 'claude'",
        )
        .fetch_one(&after)
        .await
        .unwrap();
        assert_eq!(kept, stays, "{provider}");
        after.close().await;
    }
}

/// The release before E4-6 does not know that reason, and one that it does
/// not know would leave the bell without answer.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_files_forgets_what_the_bell_told_of_them() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let before = pool(&path).await;
    account_with_membership(&before).await;
    for (number, reason) in [(1, "commented"), (2, "attached")] {
        let event = format!("0193a9a0-0000-7000-8000-0000000000f{number}");
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
             VALUES (?1, 'x', '{}', ?2, ?2, ?2)",
        )
        .bind(&event)
        .bind(AT)
        .execute(&before)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO notification
                 (id, recipient_id, event_id, organization_id, project_id, issue_id,
                  issue_number, issue_title, actor_name, reason, occurred_at)
             VALUES (?1, ?2, ?1, ?3, ?1, ?1, 1, 'Pagar', 'luis', ?4, ?5)",
        )
        .bind(&event)
        .bind(ANA)
        .bind(ORGANIZATION)
        .bind(reason)
        .bind(AT)
        .execute(&before)
        .await
        .unwrap();
    }
    before.close().await;
    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, ATTACHMENT)
        .await
        .unwrap();
    let after = pool(&path).await;
    let kept: Vec<String> = sqlx::query_scalar("SELECT reason FROM notification")
        .fetch_all(&after)
        .await
        .unwrap();
    assert_eq!(kept, ["commented"]);
}

/// The release before E2-7 only knows Scrum: the projects of the other
/// templates stay, with what refers to them, and it can read them and the
/// events of their creation. Rebuilding the table, one way and the other,
/// loses nothing of what refers to it.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_templates_keeps_the_projects() {
    const PROJECT: &str = "0193a9a0-0000-7000-8000-0000000000c1";
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let before = pool(&path).await;
    account_with_membership(&before).await;
    for statement in [
        "INSERT INTO project (id, organization_id, key, name, template, code, revision,
                              members_revision, created_at, updated_at, description)
         VALUES (?1, ?2, 'SOP', 'Soporte', 'bugs', 'H4NP7WQC3MXE', 3, 2, ?4, ?4, 'Errores')",
        "INSERT INTO membership (project_id, account_id, role, admission, revision, created_at,
                                 updated_at)
         VALUES (?1, ?3, 'admin', 1, 1, ?4, ?4)",
        "INSERT INTO project_plugin_off (project_id, plugin) VALUES (?1, 'mcp')",
        "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
         VALUES (?1, 'ProjectCreated', '{\"template\": \"bugs\", \"key\": \"SOP\"}', ?4, ?4, ?4)",
    ] {
        sqlx::query(statement)
            .bind(PROJECT)
            .bind(ORGANIZATION)
            .bind(ANA)
            .bind(AT)
            .execute(&before)
            .await
            .unwrap();
    }
    before.close().await;

    let stored = async || -> String {
        let pool = pool(&path).await;
        let stored = sqlx::query_scalar(
            "SELECT concat_ws(' ', p.key, p.name, p.template, p.code, p.revision,
                              p.members_revision, p.description, m.role, o.plugin, e.payload)
             FROM project p JOIN membership m ON m.project_id = p.id
             JOIN project_plugin_off o ON o.project_id = p.id
             JOIN change_event e ON e.id = p.id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        pool.close().await;
        stored
    };
    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, VERSIONS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_TEMPLATE)
        .await
        .unwrap();
    let kept = "SOP Soporte scrum H4NP7WQC3MXE 3 2 Errores admin mcp \
                {\"template\":\"scrum\",\"key\":\"SOP\"}";
    assert_eq!(stored().await, kept);
    // And migrating again, with a project in the table to rebuild.
    SqliteStorage::open(&path).await.unwrap().close().await;
    assert_eq!(stored().await, kept);
}

/// The release before E2-6 admits one active sprint in each project: the
/// oldest one stays, and the others go back to planned. The rules are lost.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_rules_leaves_one_active_sprint() {
    const PROJECT: &str = "0193a9a0-0000-7000-8000-0000000000d1";
    const OTHER: &str = "0193a9a0-0000-7000-8000-0000000000d2";
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let before = pool(&path).await;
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
             VALUES (?1, ?2, ?2, 'Sprint', ?3, 2, ?4, ?4)",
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

    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, OWNERSHIP_TRANSFER)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_MODE)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, COLUMN_LIMIT)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, BOARD_COLUMNS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_ACTIVITY)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, SAVED_FILTERS)
        .await
        .unwrap();
    SqliteStorage::undo_migration(&path, PROJECT_RULES)
        .await
        .unwrap();

    let after = pool(&path).await;
    let sprints =
        "SELECT substr(id, 36) || ' ' || state || ' ' || revision FROM sprint ORDER BY id";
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
        "SELECT name FROM pragma_table_info('project') WHERE name IN
             ('parallel_sprints', 'delete_with_subtasks', 'release_with_open_issues')",
    )
    .fetch_all(&after)
    .await
    .unwrap();
    assert!(columns.is_empty(), "{columns:?}");
    after.close().await;
    // The release before admits one active sprint, and this one, again,
    // several.
    SqliteStorage::open(&path).await.unwrap().close().await;
    let again = pool(&path).await;
    sqlx::query(start).execute(&again).await.unwrap();
    again.close().await;
}

/// Undoing the departures (`0054_member_departure`, E18-9) keeps whoever had
/// left out: the release before only knows of expelled members.
#[tokio::test(flavor = "multi_thread")]
async fn undoing_the_departures_leaves_outside_whoever_had_left() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;
    let before = pool(&path).await;
    account_with_membership(&before).await;
    sqlx::query("UPDATE organization_member SET role = 'member', left_at = ?1")
        .bind(AT)
        .execute(&before)
        .await
        .unwrap();
    // Nobody is expelled and gone at once.
    let both = sqlx::query("UPDATE organization_member SET expelled_at = ?1")
        .bind(AT)
        .execute(&before)
        .await;
    assert!(both.is_err());
    before.close().await;

    SqliteStorage::undo_migration(&path, MEMBER_DEPARTURE)
        .await
        .unwrap();

    let after = pool(&path).await;
    let expelled_at: Option<String> =
        sqlx::query_scalar("SELECT expelled_at FROM organization_member")
            .fetch_one(&after)
            .await
            .unwrap();
    assert_eq!(expelled_at.as_deref(), Some(AT));
    after.close().await;
}
