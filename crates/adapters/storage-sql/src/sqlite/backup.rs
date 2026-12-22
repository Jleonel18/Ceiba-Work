//! Backups of the file of the local mode (E13-4, D70): another SQLite file,
//! whole and on its own, and the way back.
//!
//! A backup is restored in two steps. [`prepare_restore`] leaves it, checked
//! and with its schema up to date, next to the database, which stays as it
//! is. [`finish_restore`] puts it in its place when nothing has the database
//! open, which for the application is before opening it. A power cut in
//! between leaves either the old database or the new one, and what was
//! prepared is finished the next time.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use ceiba_identity::application::ports::StorageError;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Row as _, SqlitePool};

use super::{MIGRATOR, SqliteStorage, create_private_file};
use crate::error::storage_error;

/// Why a backup was not made or not restored.
#[derive(Debug)]
pub enum SqliteBackupError {
    Storage(StorageError),
    /// Reading or writing a file failed.
    Io(io::Error),
    /// It is not a database of Ceiba, or it is damaged.
    Damaged,
    /// It comes from a newer version of the application.
    NewerSchema,
    /// Something else has the database open.
    InUse,
}

impl fmt::Display for SqliteBackupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => write!(formatter, "the database failed: {}", error.message),
            Self::Io(error) => write!(formatter, "the file failed: {error}"),
            Self::Damaged => write!(formatter, "it is not a database of Ceiba, or it is damaged"),
            Self::NewerSchema => write!(formatter, "it was made by a newer version of Ceiba"),
            Self::InUse => write!(formatter, "the database is open somewhere else"),
        }
    }
}

impl std::error::Error for SqliteBackupError {}

impl From<io::Error> for SqliteBackupError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<sqlx::Error> for SqliteBackupError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(storage_error(error))
    }
}

/// `path` with something after its name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or(OsStr::new("")).to_owned();
    name.push(suffix);
    path.with_file_name(name)
}

/// One connection to a file that exists, without migrating it.
async fn connect(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(false),
        )
        .await
}

/// The migrations a database has, with their checksums; none if it has no
/// schema yet.
async fn applied(pool: &SqlitePool) -> Result<Vec<(i64, Vec<u8>)>, sqlx::Error> {
    let has_schema: bool = sqlx::query_scalar(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(pool)
    .await?;
    if !has_schema {
        return Ok(Vec::new());
    }
    sqlx::query("SELECT version, checksum FROM _sqlx_migrations WHERE success ORDER BY version")
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| Ok((row.try_get("version")?, row.try_get("checksum")?)))
        .collect()
}

/// Writes a copy of `database` to `file`, which is empty or does not exist,
/// on a connection of its own and while the application works. The copy is
/// read whole before it counts: a damaged database gives no backup, so it
/// never takes the place of a good one.
pub(super) async fn back_up(database: &Path, file: &Path) -> Result<(), SqliteBackupError> {
    let target = file.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "the name of the file is not valid Unicode",
        )
    })?;
    let pool = connect(database).await?;
    let copied = sqlx::query("VACUUM INTO ?1")
        .bind(target)
        .execute(&pool)
        .await;
    pool.close().await;
    copied?;
    check(file).await?;
    OpenOptions::new().write(true).open(file)?.sync_all()?;
    Ok(())
}

/// Checks that `file` is a whole database of Ceiba that this version can
/// open.
async fn check(file: &Path) -> Result<(), SqliteBackupError> {
    // What SQLite cannot read is not a database, or no longer one.
    let pool = connect(file)
        .await
        .map_err(|_| SqliteBackupError::Damaged)?;
    let checked = check_open(&pool).await;
    pool.close().await;
    checked
}

async fn check_open(pool: &SqlitePool) -> Result<(), SqliteBackupError> {
    let damaged = |_: sqlx::Error| SqliteBackupError::Damaged;
    let findings: Vec<String> = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_all(pool)
        .await
        .map_err(damaged)?;
    let broken = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(pool)
        .await
        .map_err(damaged)?;
    let applied = applied(pool).await.map_err(damaged)?;
    if findings != ["ok"] || !broken.is_empty() || applied.is_empty() {
        return Err(SqliteBackupError::Damaged);
    }
    for (version, checksum) in applied {
        match MIGRATOR
            .iter()
            .find(|migration| migration.version == version)
        {
            None => return Err(SqliteBackupError::NewerSchema),
            Some(known) if *known.checksum != *checksum => return Err(SqliteBackupError::Damaged),
            Some(_) => {}
        }
    }
    Ok(())
}

/// Whether opening `database` would migrate what it already holds. A new
/// one holds nothing.
pub(super) async fn needs_migration(database: &Path) -> Result<bool, SqliteBackupError> {
    if !database.try_exists()? {
        return Ok(false);
    }
    let pool = connect(database).await?;
    let applied = applied(&pool).await;
    pool.close().await;
    let applied = applied?;
    Ok(!applied.is_empty()
        && MIGRATOR
            .iter()
            .any(|known| applied.iter().all(|(version, _)| *version != known.version)))
}

fn prepared(database: &Path) -> PathBuf {
    beside(database, ".restore")
}

/// Copies `backup` next to `database`, checks it and brings its schema up to
/// date, so that a backup that cannot be used is known before anything is
/// replaced. [`finish_restore`] does the rest.
pub(super) async fn prepare_restore(
    database: &Path,
    backup: &Path,
) -> Result<(), SqliteBackupError> {
    let partial = beside(database, ".restore.partial");
    remove_database(&partial)?;
    let ready = prepare(&partial, backup).await.and_then(|()| {
        File::open(&partial)?.sync_all()?;
        fs::rename(&partial, prepared(database))?;
        Ok(())
    });
    if ready.is_err() {
        // The failure is the one to report.
        let _ = remove_database(&partial);
    }
    ready
}

async fn prepare(partial: &Path, backup: &Path) -> Result<(), SqliteBackupError> {
    copy_private(backup, partial)?;
    check(partial).await?;
    let storage = SqliteStorage::open(partial)
        .await
        .map_err(SqliteBackupError::Storage)?;
    storage.close().await;
    // Out of WAL, everything is in the one file that is renamed.
    release(partial).await
}

/// Puts the backup of [`prepare_restore`] in the place of `database`, if
/// there is one, and says whether there was. What was there, damaged or not,
/// is copied to `keep` first. Nothing may have the database open.
pub(super) async fn finish_restore(
    database: &Path,
    keep: &Path,
) -> Result<bool, SqliteBackupError> {
    let prepared = prepared(database);
    if !prepared.try_exists()? {
        return Ok(false);
    }
    let log = beside(database, "-wal");
    if database.try_exists()? {
        // Any other failure is a damaged one, perhaps, which may be why it is
        // being replaced: it is kept as it is, with its log.
        if let Err(SqliteBackupError::InUse) = release(database).await {
            return Err(SqliteBackupError::InUse);
        }
        copy_private(database, keep)?;
        if log.try_exists()? {
            copy_private(&log, &beside(keep, "-wal"))?;
        }
    }
    // Before the rename: the log of the old one must not reach the new one.
    remove_if_exists(&log)?;
    remove_if_exists(&beside(database, "-shm"))?;
    fs::rename(&prepared, database)?;
    Ok(true)
}

/// Takes the database out of WAL mode, so that its one file has everything.
/// SQLite refuses while another connection has it open.
async fn release(database: &Path) -> Result<(), SqliteBackupError> {
    let pool = connect(database).await?;
    let mode: Result<String, sqlx::Error> = sqlx::query_scalar("PRAGMA journal_mode = DELETE")
        .fetch_one(&pool)
        .await;
    pool.close().await;
    match mode {
        Ok(mode) if mode.eq_ignore_ascii_case("delete") => Ok(()),
        Ok(_) => Err(SqliteBackupError::InUse),
        // SQLITE_BUSY: another connection holds the file.
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("5") => {
            Err(SqliteBackupError::InUse)
        }
        Err(error) => Err(error.into()),
    }
}

/// Copies a file to a new one that only this user reads, on the disk.
fn copy_private(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = File::open(from)?;
    remove_if_exists(to)?;
    create_private_file(to)?;
    let mut target = OpenOptions::new().write(true).open(to)?;
    io::copy(&mut source, &mut target)?;
    target.sync_all()
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes a database file and what SQLite keeps beside it.
fn remove_database(path: &Path) -> io::Result<()> {
    remove_if_exists(path)?;
    remove_if_exists(&beside(path, "-wal"))?;
    remove_if_exists(&beside(path, "-shm"))
}
