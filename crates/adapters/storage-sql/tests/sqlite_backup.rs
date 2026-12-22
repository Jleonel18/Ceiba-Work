//! Backups of the file of the local mode (E13-4, D70): a copy made while the
//! database is open gives everything back, a bad one changes nothing, and
//! what is replaced is kept.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use ceiba_storage_sql::sqlite::{SqliteBackupError, SqliteStorage};
use sqlx::migrate::Migrator;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{SqlitePool, raw_sql};

struct Folder {
    dir: tempfile::TempDir,
}

impl Folder {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn database(&self) -> PathBuf {
        self.path("ceiba.db")
    }
}

async fn pool(path: &Path) -> SqlitePool {
    SqlitePool::connect_with(SqliteConnectOptions::new().filename(path))
        .await
        .unwrap()
}

async fn add_organization(path: &Path, id: &'static str) {
    let pool = pool(path).await;
    sqlx::query(
        "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
         VALUES (?1, ?1, ?1, 1, '2026-12-22T10:00:00.000Z', '2026-12-22T10:00:00.000Z')",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
}

async fn organizations(path: &Path) -> Vec<String> {
    let pool = pool(path).await;
    let names = sqlx::query_scalar("SELECT name FROM organization ORDER BY name")
        .fetch_all(&pool)
        .await
        .unwrap();
    pool.close().await;
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_made_with_the_database_open_gives_it_back() {
    let folder = Folder::new();
    let database = folder.database();
    let storage = SqliteStorage::open(&database).await.unwrap();
    add_organization(&database, "before").await;
    let backup = folder.path("copy.db");
    SqliteStorage::back_up(&database, &backup).await.unwrap();
    assert_eq!(organizations(&backup).await, ["before"]);
    add_organization(&database, "after").await;

    // Prepared, nothing changes; and it does not finish over an open one.
    SqliteStorage::prepare_restore(&database, &backup)
        .await
        .unwrap();
    assert_eq!(organizations(&database).await, ["after", "before"]);
    let keep = folder.path("kept.db");
    let refused = SqliteStorage::finish_restore(&database, &keep).await;
    assert!(
        matches!(refused, Err(SqliteBackupError::InUse)),
        "{refused:?}"
    );
    storage.close().await;

    assert!(
        SqliteStorage::finish_restore(&database, &keep)
            .await
            .unwrap()
    );
    assert_eq!(organizations(&database).await, ["before"]);
    assert_eq!(organizations(&keep).await, ["after", "before"]);
    // Only once, and the application opens it.
    assert!(
        !SqliteStorage::finish_restore(&database, &keep)
            .await
            .unwrap()
    );
    SqliteStorage::open(&database).await.unwrap().close().await;
    assert!(folder.path("copy.db").exists());
    #[cfg(unix)]
    for file in [&database, &keep] {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{}", file.display());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_not_a_whole_backup_is_refused_and_leaves_nothing() {
    let folder = Folder::new();
    let database = folder.database();
    SqliteStorage::open(&database).await.unwrap().close().await;
    let whole = folder.path("whole.db");
    SqliteStorage::back_up(&database, &whole).await.unwrap();

    let text = folder.path("text.db");
    fs::write(&text, "nothing to do with it").unwrap();
    let empty = folder.path("empty.db");
    fs::write(&empty, "").unwrap();
    let cut = folder.path("cut.db");
    let bytes = fs::read(&whole).unwrap();
    fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    let other = folder.path("other.db");
    fs::write(&other, "").unwrap();
    let pool_ = pool(&other).await;
    raw_sql("CREATE TABLE recipe (name text)")
        .execute(&pool_)
        .await
        .unwrap();
    pool_.close().await;
    for file in [&text, &empty, &cut, &other] {
        let refused = SqliteStorage::prepare_restore(&database, file).await;
        assert!(
            matches!(refused, Err(SqliteBackupError::Damaged)),
            "{}: {refused:?}",
            file.display()
        );
    }

    let newer = pool(&whole).await;
    raw_sql(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (9999, 'later', 1, x'00', 0)",
    )
    .execute(&newer)
    .await
    .unwrap();
    newer.close().await;
    let refused = SqliteStorage::prepare_restore(&database, &whole).await;
    assert!(
        matches!(refused, Err(SqliteBackupError::NewerSchema)),
        "{refused:?}"
    );

    let keep = folder.path("kept.db");
    assert!(
        !SqliteStorage::finish_restore(&database, &keep)
            .await
            .unwrap()
    );
    let left: Vec<_> = fs::read_dir(folder.dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.contains("restore"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// A damaged database gives no backup, and can still be replaced.
#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_database_is_not_backed_up_but_is_replaced_and_kept() {
    let folder = Folder::new();
    let database = folder.database();
    SqliteStorage::open(&database).await.unwrap().close().await;
    add_organization(&database, "saved").await;
    let backup = folder.path("copy.db");
    SqliteStorage::back_up(&database, &backup).await.unwrap();
    fs::write(&database, "damaged").unwrap();

    let bad = folder.path("bad.db");
    assert!(SqliteStorage::back_up(&database, &bad).await.is_err());
    assert!(SqliteStorage::open(&database).await.is_err());
    SqliteStorage::prepare_restore(&database, &backup)
        .await
        .unwrap();
    let keep = folder.path("kept.db");
    assert!(
        SqliteStorage::finish_restore(&database, &keep)
            .await
            .unwrap()
    );
    assert_eq!(organizations(&database).await, ["saved"]);
    assert_eq!(fs::read_to_string(&keep).unwrap(), "damaged");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_schema_needs_a_migration_and_its_backup_is_brought_up_to_date() {
    let folder = Folder::new();
    let database = folder.database();
    assert!(!SqliteStorage::needs_migration(&database).await.unwrap());
    let old = folder.path("old.db");
    fs::write(&old, "").unwrap();
    assert!(!SqliteStorage::needs_migration(&old).await.unwrap());
    let old_pool = pool(&old).await;
    Migrator::with_migrations(
        sqlx::migrate!("migrations/sqlite")
            .iter()
            .filter(|migration| migration.version < 34)
            .cloned()
            .collect(),
    )
    .run(&old_pool)
    .await
    .unwrap();
    old_pool.close().await;
    assert!(SqliteStorage::needs_migration(&old).await.unwrap());

    SqliteStorage::open(&database).await.unwrap().close().await;
    assert!(!SqliteStorage::needs_migration(&database).await.unwrap());
    let backup = folder.path("copy.db");
    SqliteStorage::back_up(&old, &backup).await.unwrap();
    assert!(SqliteStorage::needs_migration(&backup).await.unwrap());
    SqliteStorage::prepare_restore(&database, &backup)
        .await
        .unwrap();
    let keep = folder.path("kept.db");
    assert!(
        SqliteStorage::finish_restore(&database, &keep)
            .await
            .unwrap()
    );
    assert!(!SqliteStorage::needs_migration(&database).await.unwrap());
}
