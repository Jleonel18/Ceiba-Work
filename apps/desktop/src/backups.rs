//! The backups of the desktop (E13-4, D70): one every day, one before an
//! upgrade changes the data, and the ones the person saves and restores
//! from the menu. Nothing here knows about windows.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ceiba_kernel::{Clock as _, SystemClock, Timestamp};
use ceiba_storage_sql::sqlite::{SqliteBackupError, SqliteStorage};
use ceiba_wiring::{
    BackupWriter, GitHubSettings, backup_name, prepare_backup_dir, replace_backup, take_backup,
    vault_with_key_file,
};

/// How the files of the backups end.
pub const EXTENSION: &str = ".backup.db";
const BEFORE_UPGRADE: &str = "before-upgrade";
const BEFORE_RESTORE: &str = "before-restore";

/// After a restart, the process that is ending may still have the database
/// open for a moment.
const RELEASE_TRIES: u32 = 20;
const RELEASE_WAIT: Duration = Duration::from_millis(150);

/// Copies the database file of the workspace.
#[derive(Debug, Clone)]
pub struct WorkspaceBackup {
    database: PathBuf,
}

impl BackupWriter for WorkspaceBackup {
    const EXTENSION: &'static str = EXTENSION;
    type Taken = ();
    type Error = SqliteBackupError;

    async fn write(&self, file: &Path) -> Result<(), SqliteBackupError> {
        SqliteStorage::back_up(&self.database, file).await
    }
}

/// Why the workspace did not open.
#[derive(Debug)]
pub enum OpenError {
    /// Another window of the application has it open.
    InUse,
    /// The database cannot be read or upgraded: a backup may bring it back.
    Data(String),
    /// The folder failed.
    Io(io::Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InUse => write!(formatter, "the workspace is open in another window"),
            Self::Data(message) => {
                write!(formatter, "the workspace could not be opened: {message}")
            }
            Self::Io(error) => write!(formatter, "the folder of the workspace failed: {error}"),
        }
    }
}

impl Error for OpenError {}

/// The folder of the data of the application: the database of the workspace
/// and its backups.
#[derive(Debug, Clone)]
pub struct Workspace {
    folder: PathBuf,
}

impl Workspace {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn database(&self) -> PathBuf {
        self.folder.join("ceiba.db")
    }

    /// What seals the tokens of GitHub, with the key of this computer (D74):
    /// apart from the database, so that no backup carries it. If it cannot
    /// be read the workspace opens all the same, without connecting with
    /// GitHub.
    pub fn github(&self) -> GitHubSettings {
        let vault = vault_with_key_file(&self.folder.join("ceiba.key")).unwrap_or_else(|error| {
            tracing::error!(error.message = %error, "the key of the tokens cannot be used");
            Default::default()
        });
        GitHubSettings {
            vault,
            ..GitHubSettings::default()
        }
    }

    /// The programs of the plugins (E11-5, D93). No backup carries them: they
    /// are downloaded again.
    pub fn plugins(&self) -> PathBuf {
        self.folder.join("plugins")
    }

    pub fn backups(&self) -> PathBuf {
        self.folder.join("backups")
    }

    pub fn writer(&self) -> WorkspaceBackup {
        WorkspaceBackup {
            database: self.database(),
        }
    }

    /// Opens the database. First it finishes the restore the person asked
    /// for, if any, and, if this version is going to change the data, it
    /// backs it up: without that backup it does not touch it.
    pub async fn open(&self) -> Result<SqliteStorage, OpenError> {
        let now = SystemClock.now();
        prepare_backup_dir(&self.backups()).map_err(OpenError::Io)?;
        self.finish_restore(now).await?;
        let data = |error: SqliteBackupError| OpenError::Data(error.to_string());
        if SqliteStorage::needs_migration(&self.database())
            .await
            .map_err(data)?
        {
            let name = backup_name(BEFORE_UPGRADE, EXTENSION, now);
            take_backup(&self.writer(), &self.backups().join(&name))
                .await
                .map_err(data)?;
            self.forget_other_upgrades(&name).map_err(OpenError::Io)?;
        }
        SqliteStorage::open(&self.database())
            .await
            .map_err(|error| OpenError::Data(error.message))
    }

    async fn finish_restore(&self, now: Timestamp) -> Result<(), OpenError> {
        let keep = self
            .backups()
            .join(backup_name(BEFORE_RESTORE, EXTENSION, now));
        for tried in 1.. {
            match SqliteStorage::finish_restore(&self.database(), &keep).await {
                Ok(true) => tracing::info!("a backup was restored"),
                Ok(false) => {}
                Err(SqliteBackupError::InUse) if tried < RELEASE_TRIES => {
                    tokio::time::sleep(RELEASE_WAIT).await;
                    continue;
                }
                Err(SqliteBackupError::InUse) => return Err(OpenError::InUse),
                Err(SqliteBackupError::Io(error)) => return Err(OpenError::Io(error)),
                Err(error) => return Err(OpenError::Data(error.to_string())),
            }
            break;
        }
        Ok(())
    }

    /// Only the backup of the last upgrade is kept.
    fn forget_other_upgrades(&self, kept: &str) -> io::Result<()> {
        let prefix = format!("ceiba-{BEFORE_UPGRADE}-");
        for entry in std::fs::read_dir(self.backups())? {
            let entry = entry?;
            let name = entry.file_name();
            let other = name
                .to_str()
                .is_some_and(|name| name.starts_with(&prefix) && name != kept);
            if other {
                std::fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    /// The name offered for a backup the person saves.
    pub fn suggested_name(&self) -> String {
        backup_name("manual", EXTENSION, SystemClock.now())
    }

    /// Saves a backup where the person chose, over what is there if they
    /// said so. The folder of the database itself is refused: a mistake
    /// there would replace it.
    pub async fn save(&self, file: &Path) -> Result<(), SqliteBackupError> {
        self.refuse_own_folder(file)?;
        replace_backup(&self.writer(), file).await
    }

    /// Checks a backup and leaves it ready: the next [`Self::open`] puts it
    /// in place, keeping what was there among the backups.
    pub async fn prepare_restore(&self, backup: &Path) -> Result<(), SqliteBackupError> {
        self.refuse_own_folder(backup)?;
        SqliteStorage::prepare_restore(&self.database(), backup).await
    }

    fn refuse_own_folder(&self, file: &Path) -> io::Result<()> {
        let parent = file
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if parent.canonicalize()? == self.folder.canonicalize()? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "that folder is the one of the database in use",
            ));
        }
        Ok(())
    }
}
