//! The files of the backups (E13-4, D68): one compressed file per backup,
//! that only this user reads, written apart and renamed when it is whole;
//! and the daily ones, of which the newest are kept.
//!
//! What a backup holds and how it is read is the business of the storage
//! adapter ([`PostgresStorage::back_up`]).

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Write as _};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ceiba_kernel::{Clock as _, SystemClock, Timestamp};
use ceiba_storage_sql::postgres::{BackupError, BackupSummary, PostgresStorage};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use crate::DatabaseUrl;

const DAILY: &str = "ceiba-";
const MANUAL: &str = "ceiba-manual-";
const EXTENSION: &str = ".backup.gz";
const PARTIAL: &str = ".partial";

const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// How often it is checked whether the backup of the day is due. A failed
/// one is tried again at this pace.
const CHECK_INTERVAL: Duration = Duration::from_secs(10 * 60);

/// `20261222T150000Z`: sorted as text, sorted by date.
fn stamp(now: Timestamp) -> String {
    let text = now.to_string();
    let seconds = text.get(..19).unwrap_or(&text);
    format!("{}Z", seconds.replace(['-', ':'], ""))
}

/// The instant of the name of a daily backup; `None` for any other file.
fn taken_at(name: &str) -> Option<Timestamp> {
    let stamp = name.strip_prefix(DAILY)?.strip_suffix(EXTENSION)?;
    if stamp.len() != 16 || !stamp.is_ascii() {
        return None;
    }
    let part = |from: usize, to: usize| stamp.get(from..to);
    let text = format!(
        "{}-{}-{}{}:{}:{}",
        part(0, 4)?,
        part(4, 6)?,
        part(6, 8)?,
        part(8, 11)?,
        part(11, 13)?,
        part(13, 16)?
    );
    Timestamp::parse_rfc3339(&text).ok()
}

/// The name of a backup made by hand, which is never deleted.
pub fn manual_name(now: Timestamp) -> String {
    format!("{MANUAL}{}{EXTENSION}", stamp(now))
}

/// Creates the directory if needed and checks that it can be written to.
pub fn prepare(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let probe = dir.join(format!(".ceiba-{}", std::process::id()));
    File::create(&probe)?;
    fs::remove_file(probe)
}

/// A new file that only this user reads: a backup holds the hashes of the
/// passwords and everything everyone wrote.
fn create_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

/// Backs up the database to `file`, which must not exist. Until it is whole
/// and on the disk it has another name, so a file with its name is always a
/// whole backup.
pub async fn take(url: &DatabaseUrl, file: &Path) -> Result<BackupSummary, BackupError> {
    if file.try_exists()? {
        return Err(BackupError::Io(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", file.display()),
        )));
    }
    let mut partial = file.as_os_str().to_owned();
    partial.push(PARTIAL);
    let partial = PathBuf::from(partial);
    let out = create_private(&partial)?;
    let taken = write(url, out).await.and_then(|taken| {
        fs::rename(&partial, file)?;
        sync_directory(file)?;
        Ok(taken)
    });
    if taken.is_err() {
        // What is left is no backup; the failure is the one to report.
        let _ = fs::remove_file(&partial);
    }
    taken
}

async fn write(url: &DatabaseUrl, out: File) -> Result<BackupSummary, BackupError> {
    let mut out = GzEncoder::new(BufWriter::new(out), Compression::default());
    let taken = PostgresStorage::back_up(url.expose(), &mut out).await?;
    let mut out = out.finish()?;
    out.flush()?;
    out.get_ref().sync_all()?;
    Ok(taken)
}

/// Makes the new name survive a power cut; only Unix syncs directories.
fn sync_directory(file: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let parent = file.parent().filter(|dir| !dir.as_os_str().is_empty());
        File::open(parent.unwrap_or(Path::new(".")))?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}

/// Restores the backup of `file` into the empty database of `url`.
pub async fn restore(url: &DatabaseUrl, file: &Path) -> Result<BackupSummary, BackupError> {
    PostgresStorage::restore(url.expose(), || {
        Ok(BufReader::new(GzDecoder::new(BufReader::new(File::open(
            file,
        )?))))
    })
    .await
}

/// The daily backups of `dir`, the oldest first.
fn daily_backups(dir: &Path) -> io::Result<Vec<(Timestamp, PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(taken) = entry.file_name().to_str().and_then(taken_at) {
            found.push((taken, entry.path()));
        }
    }
    found.sort();
    Ok(found)
}

/// Whether the backup of the day is due: the newest one is a day old, or
/// from the future (the clock was wrong), or there is none.
fn is_due(newest: Option<Timestamp>, now: Timestamp) -> bool {
    newest.is_none_or(|newest| {
        !(0..DAY_MILLIS).contains(&(now.as_unix_millis() - newest.as_unix_millis()))
    })
}

/// Deletes the daily backups beyond the newest `keep`, and what a backup
/// that was cut short (a power cut) left behind a day ago or more.
fn forget_old(dir: &Path, keep: NonZeroUsize, now: Timestamp) -> io::Result<()> {
    let backups = daily_backups(dir)?;
    let extra = backups.len().saturating_sub(keep.get());
    for (_, path) in backups.into_iter().take(extra) {
        fs::remove_file(path)?;
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let left = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_suffix(PARTIAL))
            .and_then(taken_at);
        if left.is_some_and(|left| is_due(Some(left), now)) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Backs up the database to `dir` if it is due, and then deletes the old
/// ones: never before the new one is whole.
async fn back_up_if_due(
    url: &DatabaseUrl,
    dir: &Path,
    keep: NonZeroUsize,
    now: Timestamp,
) -> Result<Option<BackupSummary>, BackupError> {
    let newest = daily_backups(dir)?.last().map(|(taken, _)| *taken);
    if !is_due(newest, now) {
        return Ok(None);
    }
    let taken = take(url, &dir.join(format!("{DAILY}{}{EXTENSION}", stamp(now)))).await?;
    forget_old(dir, keep, now)?;
    Ok(Some(taken))
}

/// Leaves a backup in `dir` every day, now if the last one is a day old:
/// what is there says when the next is due, so restarting the server neither
/// skips one nor makes one more. A failure is reported and tried again; it
/// never stops the server.
pub fn spawn_daily(url: DatabaseUrl, dir: PathBuf, keep: NonZeroUsize) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(CHECK_INTERVAL);
        every.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            match back_up_if_due(&url, &dir, keep, SystemClock.now()).await {
                Ok(Some(taken)) => tracing::info!(rows = taken.rows, "daily backup made"),
                Ok(None) => {}
                Err(error) => {
                    tracing::error!(error.message = %error, "the daily backup failed");
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    #[test]
    fn the_name_of_a_daily_backup_says_when_it_was_made() {
        let now = at("2026-12-22T15:04:05.678Z");
        assert_eq!(stamp(now), "20261222T150405Z");
        assert_eq!(
            taken_at("ceiba-20261222T150405Z.backup.gz"),
            Some(at("2026-12-22T15:04:05Z"))
        );
        for other in [
            manual_name(now).as_str(),
            "ceiba-20261222T150405Z.backup.gz.partial",
            "ceiba-20261322T150405Z.backup.gz",
            "ceiba-ñ0261222T15040Z.backup.gz",
            "notes.txt",
        ] {
            assert_eq!(taken_at(other), None, "{other}");
        }
    }

    #[test]
    fn it_is_due_a_day_after_the_newest() {
        let now = at("2026-12-22T15:00:00Z");
        assert!(is_due(None, now));
        assert!(is_due(Some(at("2026-12-21T15:00:00Z")), now));
        assert!(!is_due(Some(at("2026-12-21T15:00:01Z")), now));
        assert!(!is_due(Some(now), now));
        assert!(is_due(Some(at("2027-01-01T00:00:00Z")), now));
    }

    #[test]
    fn only_old_daily_backups_are_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let names = [
            "ceiba-20261219T150000Z.backup.gz",
            "ceiba-20261220T150000Z.backup.gz",
            "ceiba-20261221T150000Z.backup.gz",
            "ceiba-20261222T150000Z.backup.gz",
            "ceiba-20261220T150000Z.backup.gz.partial",
            "ceiba-20261222T145900Z.backup.gz.partial",
            "ceiba-manual-20250101T000000Z.backup.gz",
            "notes.txt",
        ];
        for name in names {
            File::create(dir.path().join(name)).unwrap();
        }
        let keep = NonZeroUsize::new(2).unwrap();
        forget_old(dir.path(), keep, at("2026-12-22T15:00:00Z")).unwrap();
        let mut left: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "ceiba-20261221T150000Z.backup.gz",
                "ceiba-20261222T145900Z.backup.gz.partial",
                "ceiba-20261222T150000Z.backup.gz",
                "ceiba-manual-20250101T000000Z.backup.gz",
                "notes.txt",
            ]
        );
    }

    #[test]
    fn a_directory_that_cannot_be_written_to_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        File::create(&file).unwrap();
        assert!(prepare(&file).is_err());
        assert!(prepare(&dir.path().join("new/backups")).is_ok());
    }
}
