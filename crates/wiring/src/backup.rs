//! Backups kept as files (E13-4, D68, D70), for the server and the desktop:
//! one file per backup, that only this user reads, written apart and renamed
//! when it is whole; and the daily ones, of which the newest are kept.
//!
//! What a backup holds is the business of each engine, behind
//! [`BackupWriter`].

use std::fmt::{Debug, Display};
use std::fs::{self, File, OpenOptions};
use std::future::Future;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ceiba_kernel::{Clock as _, SystemClock, Timestamp};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

const PREFIX: &str = "ceiba-";
const PARTIAL: &str = ".partial";

/// How many daily backups are kept unless told otherwise.
pub const DEFAULT_BACKUP_KEEP: NonZeroUsize = NonZeroUsize::new(7).unwrap();

const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// How often it is checked whether the backup of the day is due. A failed
/// one is tried again at this pace.
const CHECK_INTERVAL: Duration = Duration::from_secs(10 * 60);

/// How long after its last write a partial backup is taken for abandoned: a
/// running one writes all the time.
const ABANDONED_AFTER: Duration = Duration::from_secs(60 * 60);

/// Writes what a database holds to a file.
pub trait BackupWriter: Send + Sync {
    /// How the names of its files end, with the dot.
    const EXTENSION: &'static str;
    /// What it tells about a backup it made, for the logs.
    type Taken: Debug + Send;
    type Error: Display + From<io::Error> + Send;

    /// Writes a whole backup to `file`, which exists and is empty, and
    /// leaves it on the disk.
    fn write(&self, file: &Path) -> impl Future<Output = Result<Self::Taken, Self::Error>> + Send;
}

/// `20261222T150000Z`: sorted as text, sorted by date.
fn stamp(now: Timestamp) -> String {
    let text = now.to_string();
    let seconds = text.get(..19).unwrap_or(&text);
    format!("{}Z", seconds.replace(['-', ':'], ""))
}

/// The instant of the name of a daily backup; `None` for any other file.
fn taken_at(name: &str, extension: &str) -> Option<Timestamp> {
    let stamp = name.strip_prefix(PREFIX)?.strip_suffix(extension)?;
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

/// The name of a backup made for a reason (`manual`, for one made by hand),
/// which the daily ones never delete.
pub fn backup_name(reason: &str, extension: &str, now: Timestamp) -> String {
    format!("{PREFIX}{reason}-{}{extension}", stamp(now))
}

/// Creates the directory if needed and checks that it can be written to.
pub fn prepare_backup_dir(dir: &Path) -> io::Result<()> {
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
pub async fn take_backup<W: BackupWriter>(writer: &W, file: &Path) -> Result<W::Taken, W::Error> {
    if file.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", file.display()),
        )
        .into());
    }
    replace_backup(writer, file).await
}

/// As [`take_backup`], over the file if it exists: for whoever already said
/// that it may be replaced. It is, only once the new one is whole.
pub async fn replace_backup<W: BackupWriter>(
    writer: &W,
    file: &Path,
) -> Result<W::Taken, W::Error> {
    let mut partial = file.as_os_str().to_owned();
    partial.push(PARTIAL);
    let partial = PathBuf::from(partial);
    clear_abandoned(&partial)?;
    drop(create_private(&partial)?);
    let taken = writer.write(&partial).await.and_then(|taken| {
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

/// Deletes what a backup cut short (a crash) left with the name of this
/// one, which would otherwise never be free again. One still being written
/// is refused: deleting it would let its writer give the final name to the
/// half-written file of another.
fn clear_abandoned(partial: &Path) -> io::Result<()> {
    let written = match fs::metadata(partial) {
        Ok(metadata) => metadata.modified()?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    // A date in the future says nothing about its age: it is not abandoned.
    if written.elapsed().is_ok_and(|age| age >= ABANDONED_AFTER) {
        return fs::remove_file(partial);
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "{} was written less than an hour ago: another backup may be running",
            partial.display()
        ),
    ))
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

/// The daily backups of `dir`, the oldest first.
fn daily_backups(dir: &Path, extension: &str) -> io::Result<Vec<(Timestamp, PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(taken) = entry
            .file_name()
            .to_str()
            .and_then(|name| taken_at(name, extension))
        {
            found.push((taken, entry.path()));
        }
    }
    found.sort();
    Ok(found)
}

/// Leaves out the backups from the future, made while the clock was ahead:
/// they say nothing about the last days, and count again once their date
/// comes.
fn drop_future(backups: &mut Vec<(Timestamp, PathBuf)>, now: Timestamp) {
    backups.retain(|(taken, _)| *taken <= now);
}

/// Whether the backup of the day is due: the newest one is a day old, or
/// there is none. One from the future is no backup of the last day.
fn is_due(newest: Option<Timestamp>, now: Timestamp) -> bool {
    newest.is_none_or(|newest| {
        !(0..DAY_MILLIS).contains(&(now.as_unix_millis() - newest.as_unix_millis()))
    })
}

/// Deletes the daily backups beyond the newest `keep`, without counting nor
/// deleting those from the future, and what a backup
/// that was cut short (a power cut) left behind a day ago or more.
fn forget_old(dir: &Path, extension: &str, keep: NonZeroUsize, now: Timestamp) -> io::Result<()> {
    let mut backups = daily_backups(dir, extension)?;
    drop_future(&mut backups, now);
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
            .and_then(|name| taken_at(name, extension));
        if left.is_some_and(|left| is_due(Some(left), now)) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Backs up the database to `dir` if it is due, and then deletes the old
/// ones: never before the new one is whole.
async fn back_up_if_due<W: BackupWriter>(
    writer: &W,
    dir: &Path,
    keep: NonZeroUsize,
    now: Timestamp,
) -> Result<Option<W::Taken>, W::Error> {
    let mut backups = daily_backups(dir, W::EXTENSION)?;
    drop_future(&mut backups, now);
    let newest = backups.last().map(|(taken, _)| *taken);
    if !is_due(newest, now) {
        return Ok(None);
    }
    let file = dir.join(format!("{PREFIX}{}{}", stamp(now), W::EXTENSION));
    let taken = take_backup(writer, &file).await?;
    forget_old(dir, W::EXTENSION, keep, now)?;
    Ok(Some(taken))
}

/// Leaves a backup in `dir` every day, now if the last one is a day old:
/// what is there says when the next is due, so restarting neither skips one
/// nor makes one more. A failure is logged, handed to `failed` and tried
/// again; it never stops the application.
pub fn spawn_daily_backups<W: BackupWriter + 'static>(
    writer: W,
    dir: PathBuf,
    keep: NonZeroUsize,
    failed: impl Fn(&W::Error) + Send + 'static,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(CHECK_INTERVAL);
        every.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            match back_up_if_due(&writer, &dir, keep, SystemClock.now()).await {
                Ok(Some(taken)) => tracing::info!(?taken, "daily backup made"),
                Ok(None) => {}
                Err(error) => {
                    tracing::error!(error.message = %error, "the daily backup failed");
                    failed(&error);
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const EXTENSION: &str = ".backup.gz";

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    #[test]
    fn the_name_of_a_daily_backup_says_when_it_was_made() {
        let now = at("2026-12-22T15:04:05.678Z");
        assert_eq!(stamp(now), "20261222T150405Z");
        assert_eq!(
            taken_at("ceiba-20261222T150405Z.backup.gz", EXTENSION),
            Some(at("2026-12-22T15:04:05Z"))
        );
        for other in [
            backup_name("manual", EXTENSION, now).as_str(),
            "ceiba-20261222T150405Z.backup.gz.partial",
            "ceiba-20261322T150405Z.backup.gz",
            "ceiba-ñ0261222T15040Z.backup.gz",
            "notes.txt",
        ] {
            assert_eq!(taken_at(other, EXTENSION), None, "{other}");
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
        forget_old(dir.path(), EXTENSION, keep, at("2026-12-22T15:00:00Z")).unwrap();
        assert_eq!(
            names_in(dir.path()),
            [
                "ceiba-20261221T150000Z.backup.gz",
                "ceiba-20261222T145900Z.backup.gz.partial",
                "ceiba-20261222T150000Z.backup.gz",
                "ceiba-manual-20250101T000000Z.backup.gz",
                "notes.txt",
            ]
        );
    }

    struct Fake;

    impl BackupWriter for Fake {
        const EXTENSION: &'static str = EXTENSION;
        type Taken = ();
        type Error = io::Error;

        async fn write(&self, file: &Path) -> Result<(), io::Error> {
            fs::write(file, b"backup")
        }
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// The clock was ahead once, and is right again: the backup from the
    /// future neither makes one be due at every check nor takes the place of
    /// those of the last days.
    #[test]
    fn a_backup_from_the_future_does_not_push_out_the_history() {
        let dir = tempfile::tempdir().unwrap();
        let future = "ceiba-20270101T000000Z.backup.gz";
        for name in [
            "ceiba-20261221T150000Z.backup.gz",
            "ceiba-20261222T150000Z.backup.gz",
            "ceiba-20261223T150000Z.backup.gz",
            future,
        ] {
            File::create(dir.path().join(name)).unwrap();
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let keep = NonZeroUsize::new(3).unwrap();
        let mut made = 0;
        for minute in ["00", "10", "20", "30", "40", "50"] {
            let now = at(&format!("2026-12-24T15:{minute}:00Z"));
            let taken = runtime
                .block_on(back_up_if_due(&Fake, dir.path(), keep, now))
                .unwrap();
            made += usize::from(taken.is_some());
        }
        assert_eq!(made, 1, "one backup a day");
        assert_eq!(
            names_in(dir.path()),
            [
                "ceiba-20261222T150000Z.backup.gz",
                "ceiba-20261223T150000Z.backup.gz",
                "ceiba-20261224T150000Z.backup.gz",
                future,
            ]
        );
    }

    #[test]
    fn a_partial_left_by_a_crash_does_not_block_a_later_backup() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ceiba.backup.gz");
        // A crash between creating the partial and renaming it leaves this.
        let partial = dir.path().join("ceiba.backup.gz.partial");
        let left = File::create(&partial).unwrap();

        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();

        // Just written: it may be of a backup that is still running.
        let refused = runtime.block_on(replace_backup(&Fake, &file)).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert!(partial.try_exists().unwrap(), "the running one is kept");
        assert!(!file.try_exists().unwrap());

        left.set_modified(std::time::SystemTime::now() - ABANDONED_AFTER)
            .unwrap();
        runtime.block_on(replace_backup(&Fake, &file)).unwrap();

        assert_eq!(fs::read(&file).unwrap(), b"backup");
        assert!(!partial.try_exists().unwrap(), "the partial is cleared");
    }

    #[test]
    fn a_directory_that_cannot_be_written_to_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        File::create(&file).unwrap();
        assert!(prepare_backup_dir(&file).is_err());
        assert!(prepare_backup_dir(&dir.path().join("new/backups")).is_ok());
    }
}
