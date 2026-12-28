//! The GitHub plugin at work (E12-3, D74): what the operator decides about
//! it and the task that asks GitHub every so often.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::time::Duration;

use ceiba_github::application::SyncDue;
use ceiba_github::application::ports::GitHub;
use ceiba_kernel::SystemClock;
use ceiba_security::{SecretVault, new_secret_key};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use crate::engine::Engine;
use crate::ports::github_core;

/// How often GitHub is asked for each repository, unless told otherwise.
pub const DEFAULT_GITHUB_SYNC: Duration = Duration::from_secs(5 * 60);

/// How often the task looks for repositories whose time has come: what the
/// first synchronization of a repository just connected waits at most.
const LOOK_EVERY: Duration = Duration::from_secs(15);

/// What the operator decides about GitHub.
#[derive(Debug, Clone)]
pub struct GitHubSettings {
    /// Seals the tokens. Without a key no repository can be connected.
    pub vault: SecretVault,
    /// How often GitHub is asked for each repository.
    pub every: Duration,
}

impl Default for GitHubSettings {
    fn default() -> Self {
        Self {
            vault: SecretVault::default(),
            every: DEFAULT_GITHUB_SYNC,
        }
    }
}

/// Asks `github` for the repositories of every project when their time comes,
/// one at a time. What fails goes to the logs, never with a token, and is
/// tried again the next time.
pub fn spawn_github_sync<E: Engine>(
    storage: &E,
    settings: GitHubSettings,
    github: impl GitHub + Send + Sync + 'static,
) -> JoinHandle<()> {
    let repositories = storage.github();
    let core = github_core(storage);
    tokio::spawn(async move {
        let due = SyncDue {
            repositories: &repositories,
            core: &core,
            github: &github,
            vault: &settings.vault,
            clock: &SystemClock,
            every: settings.every,
        };
        let mut look = tokio::time::interval(LOOK_EVERY);
        // After a pause (a suspended machine), one look is enough.
        look.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            look.tick().await;
            loop {
                match due.next().await {
                    Ok(Some(report)) => {
                        if let Some((problem, detail)) = report.failure {
                            tracing::warn!(
                                github.repository.id = %report.repository.as_id(),
                                github.problem = problem.id(),
                                error.message = %detail,
                                "asking GitHub failed"
                            );
                        }
                    }
                    Ok(None) => break,
                    Err(error) => {
                        tracing::error!(
                            error.message = %error.message,
                            "looking for the repositories to ask GitHub for failed"
                        );
                        break;
                    }
                }
            }
        }
    })
}

/// The vault of an installation of one person: its key is in a file next to
/// the database, that only its user can read, created the first time.
///
/// Whoever can read that folder can read both. What it protects is a copy of
/// the database that leaves the computer, such as a backup: it does not
/// carry the key (D74).
pub fn vault_with_key_file(file: &Path) -> io::Result<SecretVault> {
    let key = match fs::read_to_string(file) {
        Ok(key) => key,
        Err(error) if error.kind() == io::ErrorKind::NotFound => create_key(file)?,
        Err(error) => return Err(error),
    };
    SecretVault::with_key(key.trim())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the key is too short"))
}

/// Whole or not at all: it is written apart and then takes its name.
fn create_key(file: &Path) -> io::Result<String> {
    let key = new_secret_key().ok_or_else(|| io::Error::other("no random source"))?;
    let draft = file.with_extension("key.new");
    match fs::remove_file(&draft) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut written = private_file(&draft)?;
    written.write_all(key.as_bytes())?;
    written.sync_all()?;
    drop(written);
    fs::rename(&draft, file)?;
    Ok(key)
}

fn private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_github::application::ports::TokenVault as _;
    use ceiba_github::domain::AccessToken;

    use super::*;

    #[test]
    fn the_key_is_created_once_and_only_its_user_reads_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("ceiba.key");
        let token = AccessToken::new("gh-token").unwrap();
        let sealed = vault_with_key_file(&file)
            .unwrap()
            .seal(&token, "here")
            .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let opened = vault_with_key_file(&file).unwrap().open(&sealed, "here");
        assert_eq!(opened.unwrap().expose(), "gh-token");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_key_is_neither_used_nor_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("ceiba.key");
        fs::write(&file, "short").unwrap();
        assert!(vault_with_key_file(&file).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "short");
    }
}
