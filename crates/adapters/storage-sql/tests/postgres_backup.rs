//! Backups of PostgreSQL (E13-4, D68): a backup restored into an empty
//! database gives back every row of every table, a backup of an older schema
//! is brought up to date, and nothing else is written over. It needs
//! `CEIBA_TEST_POSTGRES_URL`; without it, it is skipped with a notice.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{self, BufReader, Cursor, Read};
use std::str::FromStr;
use std::sync::atomic::{AtomicUsize, Ordering};

use ceiba_kernel::{Clock as _, Id, SystemClock};
use ceiba_storage_sql::postgres::{BackupError, PostgresStorage};
use sqlx::migrate::Migrator;
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, ConnectOptions as _, PgPool, Row as _};

struct Database {
    admin: PgPool,
    name: String,
    url: String,
    pool: PgPool,
}

impl Database {
    /// New and empty; `None` when no server was configured for the tests.
    async fn empty() -> Option<Self> {
        let Ok(admin_url) = std::env::var("CEIBA_TEST_POSTGRES_URL") else {
            eprintln!("skipped: set CEIBA_TEST_POSTGRES_URL to run the PostgreSQL tests");
            return None;
        };
        let options = PgConnectOptions::from_str(&admin_url).unwrap();
        let admin = PgPool::connect_with(options.clone()).await.unwrap();
        let id = Id::new_v7(SystemClock.now()).to_string().replace('-', "");
        let name = format!("ceiba_backup_{id}");
        // The name is generated here, never taken from outside.
        sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .unwrap();
        let options = options.database(&name);
        let url = options.to_url_lossy().to_string();
        let pool = PgPool::connect_with(options).await.unwrap();
        Some(Self {
            admin,
            name,
            url,
            pool,
        })
    }

    async fn drop(self) {
        self.pool.close().await;
        sqlx::query(AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.name
        )))
        .execute(&self.admin)
        .await
        .unwrap();
        self.admin.close().await;
    }

    async fn run(&self, sql: &'static str) {
        sqlx::raw_sql(sql).execute(&self.pool).await.unwrap();
    }

    /// Every row of every table, as text and in order.
    async fn contents(&self) -> Vec<(String, Vec<String>)> {
        let names: Vec<String> = sqlx::query_scalar(
            "SELECT relname::text FROM pg_class
             WHERE relnamespace = 'public'::regnamespace AND relkind = 'r'
               AND relname <> '_sqlx_migrations' ORDER BY relname",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap();
        let mut contents = Vec::new();
        for name in names {
            let query = format!("SELECT t::text AS line FROM \"{name}\" t ORDER BY 1");
            let rows = sqlx::query(AssertSqlSafe(query))
                .fetch_all(&self.pool)
                .await
                .unwrap();
            contents.push((name, rows.iter().map(|row| row.get("line")).collect()));
        }
        contents
    }
}

/// Rows with everything a copy could spoil: line breaks, tabs, backslashes,
/// the mark of the end of a table, quotes, nothing and other alphabets.
const ROWS: &str = r#"
INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
SELECT '0193a9a0-0000-7000-8000-000000000001', E'\\.', 'AAAABBBBCCCC', 1,
       '2026-11-20T10:00:00.123Z', '2026-11-20T10:00:00.123Z';
INSERT INTO project (id, organization_id, key, name, template, code, revision, members_revision,
                     created_at, updated_at, description)
VALUES ('0193a9a0-0000-7000-8000-000000000002', '0193a9a0-0000-7000-8000-000000000001', 'APP',
        E'Tab\tÑandú 木', 'scrum', 'DDDDEEEEFFFF', 1, 1, '2026-11-20T10:00:00.5Z',
        '2026-11-20T10:00:00.5Z', E'one\ntwo\r\n\\.\n"\\N"');
INSERT INTO project_key (organization_id, key, project_id)
VALUES ('0193a9a0-0000-7000-8000-000000000001', 'APP', '0193a9a0-0000-7000-8000-000000000002');
INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
VALUES ('0193a9a0-0000-7000-8000-000000000003', 'issue_created',
        '{"issue_id": "x", "text": "a\\nb"}', '2026-11-20T10:00:00Z',
        '2026-11-20T10:00:00Z', '2026-11-20T10:00:00Z');
INSERT INTO issue (id, project_id, organization_id, number, type, title, status_id, reporter_id,
                   revision, created_at, updated_at, rank)
VALUES ('0193a9a0-0000-7000-8000-000000000004', '0193a9a0-0000-7000-8000-000000000002',
        '0193a9a0-0000-7000-8000-000000000001', 1, 'task', 'Pagar',
        '0193a9a0-0000-7000-8000-000000000005', '0193a9a0-0000-7000-8000-000000000006', 1,
        '2026-11-20T10:00:00Z', '2026-11-20T10:00:00Z', 'i');
INSERT INTO attachment (id, issue_id, uploader_id, file_name, media_type, size_bytes, created_at)
VALUES ('0193a9a0-0000-7000-8000-000000000007', '0193a9a0-0000-7000-8000-000000000004',
        '0193a9a0-0000-7000-8000-000000000006', E'a\\.png', 'image/png', 9, '2026-11-20T10:00:00Z');
INSERT INTO attachment_content (attachment_id, content)
VALUES ('0193a9a0-0000-7000-8000-000000000007', '\x005c2e0a0d5c00ff0a');
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_gives_back_every_row_and_only_into_an_empty_database() {
    let (Some(source), Some(target)) = (Database::empty().await, Database::empty().await) else {
        return;
    };
    PostgresStorage::connect(&source.url)
        .await
        .unwrap()
        .close()
        .await;
    source.run(ROWS).await;
    let sequences: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_class WHERE relkind = 'S'")
        .fetch_one(&source.pool)
        .await
        .unwrap();
    assert_eq!(sequences, 0, "a backup does not keep sequences");

    let mut backup = Vec::new();
    let taken = PostgresStorage::back_up(&source.url, &mut backup)
        .await
        .unwrap();
    let restored = PostgresStorage::restore(&target.url, || Ok(Cursor::new(backup.clone())))
        .await
        .unwrap();
    assert_eq!(restored, taken);
    let contents = source.contents().await;
    assert_eq!(taken.tables, contents.len());
    assert!(
        contents
            .iter()
            .any(|(name, rows)| name == "project" && rows.len() == 1)
    );
    assert_eq!(target.contents().await, contents);
    // The server opens it.
    PostgresStorage::connect(&target.url)
        .await
        .unwrap()
        .close()
        .await;

    // Not over what is there, and nothing of a damaged one.
    let again = PostgresStorage::restore(&target.url, || Ok(Cursor::new(backup.clone()))).await;
    assert!(matches!(again, Err(BackupError::NotEmpty)));
    let empty = Database::empty().await.unwrap();
    let cut = &backup[..backup.len() - 3];
    let refused = PostgresStorage::restore(&empty.url, || Ok(Cursor::new(cut))).await;
    assert!(matches!(refused, Err(BackupError::Damaged(_))));
    let newer = String::from_utf8(backup.clone()).unwrap().replacen(
        &format!("\"schema\":{}", taken.schema),
        "\"schema\":9999",
        1,
    );
    let refused = PostgresStorage::restore(&empty.url, || Ok(Cursor::new(newer.as_bytes()))).await;
    assert!(matches!(refused, Err(BackupError::NewerSchema { .. })));
    assert_eq!(empty.contents().await, vec![]);
    for database in [source, target, empty] {
        database.drop().await;
    }
}

/// A backup from before 0034 gets the keys of its projects from the
/// migration, as an upgrade of the original would.
#[tokio::test(flavor = "multi_thread")]
async fn a_backup_of_an_older_schema_is_brought_up_to_date() {
    let (Some(source), Some(target)) = (Database::empty().await, Database::empty().await) else {
        return;
    };
    Migrator::with_migrations(
        sqlx::migrate!("migrations/postgres")
            .iter()
            .filter(|migration| migration.version < 34)
            .cloned()
            .collect(),
    )
    .run(&source.pool)
    .await
    .unwrap();
    source
        .run(
            "INSERT INTO organization
                 (id, name, team_code, revision, created_at, updated_at)
             VALUES ('0193a9a0-0000-7000-8000-000000000001', 'Ceiba', 'AAAABBBBCCCC', 1,
                     now(), now());
             INSERT INTO project (id, organization_id, key, name, template, code, revision,
                                  members_revision, created_at, updated_at)
             VALUES ('0193a9a0-0000-7000-8000-000000000002',
                     '0193a9a0-0000-7000-8000-000000000001', 'APP', 'App', 'scrum',
                     'DDDDEEEEFFFF', 1, 1, now(), now());",
        )
        .await;
    let mut backup = Vec::new();
    let taken = PostgresStorage::back_up(&source.url, &mut backup)
        .await
        .unwrap();
    assert_eq!(taken.schema, 33);
    PostgresStorage::restore(&target.url, || Ok(Cursor::new(backup.clone())))
        .await
        .unwrap();
    let keys: Vec<String> = sqlx::query_scalar("SELECT key FROM project_key")
        .fetch_all(&target.pool)
        .await
        .unwrap();
    assert_eq!(keys, ["APP"]);
    source.drop().await;
    target.drop().await;
}

/// A backup whose reading fails once it has given `left` bytes, as a disk or
/// a connection that goes away.
struct CutShort<'a> {
    bytes: &'a [u8],
    left: usize,
}

impl Read for CutShort<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("cut short"));
        }
        let size = buffer.len().min(self.left).min(self.bytes.len());
        buffer[..size].copy_from_slice(&self.bytes[..size]);
        self.bytes = &self.bytes[size..];
        self.left -= size;
        Ok(size)
    }
}

/// A restore cut halfway leaves the database as empty as it was: it is only
/// run again.
#[tokio::test(flavor = "multi_thread")]
async fn a_restore_cut_halfway_is_run_again() {
    let (Some(source), Some(target)) = (Database::empty().await, Database::empty().await) else {
        return;
    };
    PostgresStorage::connect(&source.url)
        .await
        .unwrap()
        .close()
        .await;
    source.run(ROWS).await;
    let mut backup = Vec::new();
    PostgresStorage::back_up(&source.url, &mut backup)
        .await
        .unwrap();

    // The first reading checks the backup, and the second one restores it.
    let readings = AtomicUsize::new(0);
    let cut = PostgresStorage::restore(&target.url, || {
        let left = match readings.fetch_add(1, Ordering::Relaxed) {
            0 => usize::MAX,
            _ => backup.len() - 20,
        };
        Ok(BufReader::new(CutShort {
            bytes: &backup,
            left,
        }))
    })
    .await;
    assert!(matches!(cut, Err(BackupError::Io(_))), "{cut:?}");
    assert_eq!(target.contents().await, vec![]);

    PostgresStorage::restore(&target.url, || Ok(Cursor::new(backup.clone())))
        .await
        .unwrap();
    assert_eq!(target.contents().await, source.contents().await);
    source.drop().await;
    target.drop().await;
}
