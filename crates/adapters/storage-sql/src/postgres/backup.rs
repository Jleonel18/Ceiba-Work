//! Backups of the database of the server (E13-4, D68): one stream with
//! every table, read in one snapshot while the server works, and the way
//! back to an empty database.
//!
//! The format is text, one line per row:
//!
//! ```text
//! ceiba-backup 1
//! {"schema":34}
//! table account id,username,…
//! <rows, as COPY writes them>
//! \.
//! end <tables> <rows>
//! ```
//!
//! `COPY` never writes a raw line break inside a row nor a row that is
//! `\.`, so both are safe to split on. The last line tells a whole backup
//! from one cut short. Compressing it and where it is kept is the business
//! of whoever calls.

use std::fmt;
use std::io::{self, BufRead, Write};
use std::str::FromStr;

use ceiba_identity::application::ports::StorageError;
use futures_util::StreamExt as _;
use serde_json::{Value, json};
use sqlx::migrate::Migrator;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, Row as _};

use super::MIGRATOR;
use crate::error::storage_error;

const FORMAT: &str = "ceiba-backup 1";
const END_OF_TABLE: &[u8] = b"\\.\n";
/// Rows go to the database in pieces of about this size.
const CHUNK: usize = 64 * 1024;

/// Why a backup was not taken, or not restored.
#[derive(Debug)]
pub enum BackupError {
    Storage(StorageError),
    /// Reading or writing the backup failed.
    Io(io::Error),
    /// It is not a backup, or it is damaged or cut short.
    Damaged(&'static str),
    /// The backup comes from a newer version of the server.
    NewerSchema {
        backup: i64,
        known: i64,
    },
    /// The database to restore into already has tables.
    NotEmpty,
}

impl fmt::Display for BackupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => write!(formatter, "the database failed: {}", error.message),
            Self::Io(error) => write!(formatter, "the file failed: {error}"),
            Self::Damaged(why) => write!(formatter, "it is not a whole backup: {why}"),
            Self::NewerSchema { backup, known } => write!(
                formatter,
                "the backup has the schema {backup} and this version only knows up to {known}: \
                 restore it with the version of the server that made it, or a newer one"
            ),
            Self::NotEmpty => write!(
                formatter,
                "the database is not empty: a backup is only restored into a new, empty one"
            ),
        }
    }
}

impl std::error::Error for BackupError {}

impl From<io::Error> for BackupError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<sqlx::Error> for BackupError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(storage_error(error))
    }
}

/// What a backup holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupSummary {
    /// The number of the last migration of its schema.
    pub schema: i64,
    pub tables: usize,
    pub rows: u64,
}

struct Table {
    name: String,
    columns: Vec<String>,
}

/// An identifier of the database as SQL writes it.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

impl Table {
    /// `"name" ("one", "two")`, for `COPY`.
    fn target(&self) -> String {
        let columns: Vec<String> = self.columns.iter().map(|name| quoted(name)).collect();
        format!("{} ({})", quoted(&self.name), columns.join(", "))
    }
}

/// The tables of the application with the columns that can be written (not
/// the generated ones), each after the tables it refers to.
async fn tables(connection: &mut PgConnection) -> Result<Vec<Table>, sqlx::Error> {
    let columns = sqlx::query(
        "SELECT c.relname::text AS name, a.attname::text AS column_name
         FROM pg_class c
         JOIN pg_attribute a ON a.attrelid = c.oid
         WHERE c.relnamespace = current_schema()::regnamespace
           AND c.relkind = 'r' AND c.relname <> '_sqlx_migrations'
           AND a.attnum > 0 AND NOT a.attisdropped AND a.attgenerated = ''
         ORDER BY c.relname, a.attnum",
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut waiting: Vec<Table> = Vec::new();
    for row in columns {
        let name: String = row.try_get("name")?;
        let column: String = row.try_get("column_name")?;
        match waiting.last_mut().filter(|table| table.name == name) {
            Some(table) => table.columns.push(column),
            None => waiting.push(Table {
                name,
                columns: vec![column],
            }),
        }
    }
    // A table that refers to itself is copied in one statement, which
    // checks its references at the end.
    let references: Vec<(String, String)> = sqlx::query(
        "SELECT c.relname::text AS name, r.relname::text AS parent
         FROM pg_constraint f
         JOIN pg_class c ON c.oid = f.conrelid
         JOIN pg_class r ON r.oid = f.confrelid
         WHERE f.contype = 'f' AND f.conrelid <> f.confrelid
           AND c.relnamespace = current_schema()::regnamespace",
    )
    .fetch_all(&mut *connection)
    .await?
    .iter()
    .map(|row| Ok((row.try_get("name")?, row.try_get("parent")?)))
    .collect::<Result<_, sqlx::Error>>()?;

    let mut ordered = Vec::with_capacity(waiting.len());
    while !waiting.is_empty() {
        let free = waiting.iter().position(|table| {
            references.iter().all(|(name, parent)| {
                *name != table.name || waiting.iter().all(|other| other.name != *parent)
            })
        });
        let Some(free) = free else {
            // Never with our schema: its test restores every table.
            return Err(sqlx::Error::Protocol(
                "the tables refer to each other in a circle".to_owned(),
            ));
        };
        ordered.push(waiting.remove(free));
    }
    Ok(ordered)
}

async fn connect(url: &str, application: &str) -> Result<PgPool, BackupError> {
    let options = PgConnectOptions::from_str(url)?.application_name(application);
    Ok(PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?)
}

/// Writes a backup of the database of `url` to `out`, on a connection of
/// its own and without migrating it. Everything is read in one snapshot, so
/// it is consistent although the server goes on working.
pub(super) async fn back_up(
    url: &str,
    out: &mut (impl Write + Send),
) -> Result<BackupSummary, BackupError> {
    let pool = connect(url, "ceiba-server backup").await?;
    let taken = write_backup(&pool, out).await;
    pool.close().await;
    taken
}

async fn write_backup(
    pool: &PgPool,
    out: &mut (impl Write + Send),
) -> Result<BackupSummary, BackupError> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let schema: i64 =
        sqlx::query_scalar("SELECT coalesce(max(version), 0) FROM _sqlx_migrations WHERE success")
            .fetch_one(&mut *transaction)
            .await?;
    writeln!(out, "{FORMAT}")?;
    writeln!(out, "{}", json!({ "schema": schema }))?;
    let tables = tables(&mut transaction).await?;
    let mut rows = 0;
    for table in &tables {
        writeln!(out, "table {} {}", table.name, table.columns.join(","))?;
        let statement = format!("COPY {} TO STDOUT", table.target());
        let mut data = transaction.copy_out_raw(&statement).await?;
        while let Some(piece) = data.next().await {
            let piece = piece?;
            // Each row ends with the only raw line break it has.
            rows += count_lines(&piece);
            out.write_all(&piece)?;
        }
        out.write_all(END_OF_TABLE)?;
    }
    writeln!(out, "end {} {rows}", tables.len())?;
    out.flush()?;
    Ok(BackupSummary {
        schema,
        tables: tables.len(),
        rows,
    })
}

fn count_lines(bytes: &[u8]) -> u64 {
    bytes.iter().map(|byte| u64::from(*byte == b'\n')).sum()
}

/// A line of the backup with its line break; `None` at its end.
fn line<'a>(from: &mut impl BufRead, buffer: &'a mut Vec<u8>) -> io::Result<Option<&'a [u8]>> {
    buffer.clear();
    from.read_until(b'\n', buffer)?;
    Ok((!buffer.is_empty()).then_some(buffer.as_slice()))
}

fn text(line: &[u8]) -> Option<&str> {
    std::str::from_utf8(line).ok()?.strip_suffix('\n')
}

/// Reads the two lines of the head and answers the schema.
fn read_head(from: &mut impl BufRead) -> Result<i64, BackupError> {
    let mut buffer = Vec::new();
    let format = line(from, &mut buffer)?.and_then(text);
    if format != Some(FORMAT) {
        return Err(BackupError::Damaged("it does not start as one"));
    }
    line(from, &mut buffer)?
        .and_then(text)
        .and_then(|head| serde_json::from_str::<Value>(head).ok())
        .and_then(|head| head["schema"].as_i64())
        .ok_or(BackupError::Damaged("its head cannot be read"))
}

/// What follows the head, or the rows of a table.
enum Section {
    Table(Table),
    End { tables: usize, rows: u64 },
}

fn read_section(from: &mut impl BufRead) -> Result<Section, BackupError> {
    let mut buffer = Vec::new();
    let words: Vec<&str> = line(from, &mut buffer)?
        .and_then(text)
        .ok_or(BackupError::Damaged("it is cut short"))?
        .split(' ')
        .collect();
    match words.as_slice() {
        ["table", name, columns] => Ok(Section::Table(Table {
            name: (*name).to_owned(),
            columns: columns.split(',').map(str::to_owned).collect(),
        })),
        ["end", tables, rows] => match (tables.parse(), rows.parse()) {
            (Ok(tables), Ok(rows)) => Ok(Section::End { tables, rows }),
            _ => Err(BackupError::Damaged("its last line cannot be read")),
        },
        _ => Err(BackupError::Damaged("a table does not start as one")),
    }
}

/// Reads a backup from its start to its end, without a database, and
/// answers what it holds if it is whole.
pub fn check_backup(from: &mut impl BufRead) -> Result<BackupSummary, BackupError> {
    let schema = read_head(from)?;
    let mut buffer = Vec::new();
    let (mut tables, mut rows) = (0, 0);
    loop {
        match read_section(from)? {
            Section::Table(_) => {
                tables += 1;
                loop {
                    match line(from, &mut buffer)? {
                        None => return Err(BackupError::Damaged("it is cut short")),
                        Some(END_OF_TABLE) => break,
                        Some(_) => rows += 1,
                    }
                }
            }
            Section::End {
                tables: expected_tables,
                rows: expected_rows,
            } => {
                if (tables, rows) != (expected_tables, expected_rows) {
                    return Err(BackupError::Damaged("it lacks rows"));
                }
                if line(from, &mut buffer)?.is_some() {
                    return Err(BackupError::Damaged("it goes on after its end"));
                }
                return Ok(BackupSummary {
                    schema,
                    tables,
                    rows,
                });
            }
        }
    }
}

/// Restores a backup into the empty database of `url` and brings its schema
/// up to date. `open` opens the backup from its start: it is read once to
/// check it before anything is written, and again to restore it.
pub(super) async fn restore<R: BufRead + Send>(
    url: &str,
    open: impl Fn() -> io::Result<R>,
) -> Result<BackupSummary, BackupError> {
    let summary = check_backup(&mut open()?)?;
    let known = MIGRATOR
        .iter()
        .map(|migration| migration.version)
        .max()
        .unwrap_or(0);
    if summary.schema > known {
        return Err(BackupError::NewerSchema {
            backup: summary.schema,
            known,
        });
    }
    let pool = connect(url, "ceiba-server restore").await?;
    let restored = write_database(&pool, &mut open()?, summary).await;
    pool.close().await;
    restored.map(|()| summary)
}

async fn write_database(
    pool: &PgPool,
    from: &mut (impl BufRead + Send),
    summary: BackupSummary,
) -> Result<(), BackupError> {
    // Everything in one transaction, the schema too: a restore cut halfway
    // leaves the database empty, and it is only run again.
    let mut transaction = pool.begin().await?;
    let relations: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_class
         WHERE relnamespace = current_schema()::regnamespace AND relkind IN ('r', 'p', 'v', 'm')",
    )
    .fetch_one(&mut *transaction)
    .await?;
    if relations > 0 {
        return Err(BackupError::NotEmpty);
    }
    // The schema the backup was taken with; the rest of the migrations then
    // change its data as they would have changed the original.
    Migrator::with_migrations(
        MIGRATOR
            .iter()
            .filter(|migration| migration.version <= summary.schema)
            .cloned()
            .collect(),
    )
    .run(&mut *transaction)
    .await
    .map_err(storage_error)
    .map_err(BackupError::Storage)?;

    // Every table the schema has: the names of the file are only compared
    // with them, so nothing in it reaches the SQL. Those a migration filled
    // are emptied: the backup brings their rows.
    let existing = tables(&mut transaction).await?;
    let names: Vec<String> = existing.iter().map(|table| quoted(&table.name)).collect();
    if !names.is_empty() {
        sqlx::query(AssertSqlSafe(format!("TRUNCATE {}", names.join(", "))))
            .execute(&mut *transaction)
            .await?;
    }
    read_head(from)?;
    let mut buffer = Vec::new();
    while let Section::Table(table) = read_section(from)? {
        let known = existing.iter().any(|found| {
            found.name == table.name
                && table
                    .columns
                    .iter()
                    .all(|column| found.columns.contains(column))
        });
        if !known {
            return Err(BackupError::Damaged(
                "it has a table that its schema does not",
            ));
        }
        let statement = format!("COPY {} FROM STDIN", table.target());
        let mut copy = transaction.copy_in_raw(&statement).await?;
        let mut chunk = Vec::with_capacity(CHUNK);
        while let Some(row) = line(from, &mut buffer)? {
            if row == END_OF_TABLE {
                break;
            }
            chunk.extend_from_slice(row);
            if chunk.len() >= CHUNK {
                copy.send(chunk.as_slice()).await?;
                chunk.clear();
            }
        }
        copy.send(chunk.as_slice()).await?;
        copy.finish().await?;
    }
    MIGRATOR
        .run(&mut *transaction)
        .await
        .map_err(storage_error)
        .map_err(BackupError::Storage)?;
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const WHOLE: &str = "ceiba-backup 1\n{\"schema\":34}\ntable a id,name\n1\tx\\ny\n2\t\\\\.\n\\.\ntable b id\n\\.\nend 2 2\n";

    fn check(text: &str) -> Result<BackupSummary, BackupError> {
        check_backup(&mut text.as_bytes())
    }

    #[test]
    fn a_whole_backup_tells_what_it_holds() {
        assert_eq!(
            check(WHOLE).unwrap(),
            BackupSummary {
                schema: 34,
                tables: 2,
                rows: 2
            }
        );
    }

    #[test]
    fn a_backup_cut_at_any_point_is_damaged() {
        for length in 0..WHOLE.len() {
            assert!(
                matches!(check(&WHOLE[..length]), Err(BackupError::Damaged(_))),
                "{length}"
            );
        }
    }

    #[test]
    fn a_backup_with_a_row_less_or_something_after_it_is_damaged() {
        assert!(check(&WHOLE.replace("1\tx\\ny\n", "")).is_err());
        assert!(check(&format!("{WHOLE}more\n")).is_err());
    }
}
