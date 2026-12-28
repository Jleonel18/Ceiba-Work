//! The folder of the programs, and how they get there (D91, E11-5, E11-6).
//!
//! `<folder>/<version>/<program>` and its signature `<program>.sig`.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ceiba_plugins::application::ports::{DownloadError, PluginPrograms, StorageError};
use ceiba_plugins::domain::Plugin;
use tokio::io::AsyncReadExt;
use tokio::sync::Mutex;

use crate::child;
use crate::signature::{ProgramKey, SIGNATURE_LENGTH, system};

/// The biggest program that is downloaded or run.
pub const PROGRAM_LIMIT: u64 = 30 * 1024 * 1024;

/// What is downloaded of a signature at most. One of another length than
/// [`SIGNATURE_LENGTH`] comes, and is not to be trusted.
const SIGNATURE_DOWNLOAD_LIMIT: u64 = 1024;

/// How the folders where a download is made begin.
const TEMPORARY: &str = ".download-";

/// Where the programs are published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// What goes before the name of each file; it ends with `/`.
    prefix: String,
    /// The only protocol curl may use, also after a redirection.
    protocol: &'static str,
}

impl Source {
    /// The release on GitHub of that version of the application.
    pub fn release(version: &str) -> Self {
        Self {
            prefix: format!(
                "https://github.com/Jleonel18/Ceiba-Work/releases/download/v{version}/"
            ),
            protocol: "=https",
        }
    }

    /// Another place, for tests and for whoever builds Ceiba. `None` unless
    /// it begins with `https://` or `file://`.
    pub fn at(prefix: &str) -> Option<Self> {
        let protocol = if prefix.starts_with("https://") {
            "=https"
        } else if prefix.starts_with("file://") {
            "=file"
        } else {
            return None;
        };
        let slash = if prefix.ends_with('/') { "" } else { "/" };
        Some(Self {
            prefix: format!("{prefix}{slash}"),
            protocol,
        })
    }
}

/// Whether a version can be a piece of a path: nothing that leaves the
/// folder.
fn is_path_piece(version: &str) -> bool {
    let known = |letter: char| letter.is_ascii_alphanumeric() || ".+-".contains(letter);
    !matches!(version, "" | "." | "..") && version.chars().all(known)
}

/// The name of the program of a plugin, without the ending of the system.
/// `None` for those the application carries inside.
fn base_name(plugin: Plugin) -> Option<&'static str> {
    match plugin {
        Plugin::GitHub => Some("ceiba-plugin-github"),
        Plugin::Ai => Some("ceiba-plugin-ai"),
        Plugin::Notifications | Plugin::Email | Plugin::Mcp => None,
    }
}

fn file_name(base: &str) -> String {
    format!("{base}{}", std::env::consts::EXE_SUFFIX)
}

/// The name a program is published with; its signature adds `.sig`.
fn asset_name(base: &str) -> String {
    format!("{base}-{}{}", system(), std::env::consts::EXE_SUFFIX)
}

/// One lock for each program, and one for the version folders, which they
/// share.
#[derive(Debug, Default)]
struct Locks {
    github: Mutex<()>,
    ai: Mutex<()>,
    folders: Mutex<()>,
}

/// The folder of the programs of the plugins.
#[derive(Debug, Clone)]
pub struct PluginStore {
    folder: PathBuf,
    source: Source,
    key: Option<ProgramKey>,
    /// `None` if it cannot be one: then there is no program.
    version: Option<String>,
    limit: u64,
    locks: Arc<Locks>,
}

impl PluginStore {
    /// The programs of the `version` of the application, kept in `folder`.
    /// Without a key nothing is downloaded or run. A version that could not
    /// be the name of a folder is treated the same.
    pub fn new(folder: PathBuf, source: Source, key: Option<ProgramKey>, version: &str) -> Self {
        Self {
            folder,
            source,
            key,
            version: is_path_piece(version).then(|| version.to_owned()),
            limit: PROGRAM_LIMIT,
            locks: Arc::default(),
        }
    }

    /// With another size limit for a program than [`PROGRAM_LIMIT`]: for
    /// tests, whose programs are built without optimizing.
    pub fn with_program_limit(mut self, bytes: u64) -> Self {
        self.limit = bytes;
        self
    }

    fn lock(&self, plugin: Plugin) -> Option<&Mutex<()>> {
        match plugin {
            Plugin::GitHub => Some(&self.locks.github),
            Plugin::Ai => Some(&self.locks.ai),
            Plugin::Notifications | Plugin::Email | Plugin::Mcp => None,
        }
    }

    /// The program of the plugin, if it is here and Ceiba signed it. It is
    /// read and checked each time: it may have been changed since.
    pub(crate) async fn program(&self, plugin: Plugin) -> Option<PathBuf> {
        let version = self.version.as_deref()?;
        let path = self
            .folder
            .join(version)
            .join(file_name(base_name(plugin)?));
        self.is_signed(plugin, &path, &signature_of(&path))
            .await
            .then_some(path)
    }

    /// Whether those files are a program of that plugin for this version and
    /// system.
    async fn is_signed(&self, plugin: Plugin, program: &Path, signature: &Path) -> bool {
        let (Some(key), Some(version)) = (self.key, self.version.as_deref()) else {
            return false;
        };
        let Ok(signature) = read_at_most(signature, SIGNATURE_LENGTH as u64).await else {
            return false;
        };
        let Ok(program) = read_at_most(program, self.limit).await else {
            return false;
        };
        key.verifies(plugin.id(), version, &system(), &program, &signature)
    }

    /// Brings program and signature to `temporary`, and moves them into
    /// place only if they are what Ceiba signed.
    async fn fetch(
        &self,
        plugin: Plugin,
        base: &str,
        version: &str,
        temporary: &Path,
    ) -> Result<(), DownloadError> {
        let program = temporary.join(file_name(base));
        let signature = signature_of(&program);
        let asset = asset_name(base);
        self.curl(&asset, &program, self.limit).await?;
        self.curl(
            &format!("{asset}.sig"),
            &signature,
            SIGNATURE_DOWNLOAD_LIMIT,
        )
        .await?;
        if !self.is_signed(plugin, &program, &signature).await {
            return Err(DownloadError::NotTrusted);
        }
        make_executable(&program).await.map_err(storage)?;

        let _folders = self.locks.folders.lock().await;
        let place = self.folder.join(version);
        tokio::fs::create_dir_all(&place).await.map_err(storage)?;
        let kept = place.join(file_name(base));
        let kept_signature = signature_of(&kept);
        let moved = match tokio::fs::rename(&signature, &kept_signature).await {
            Ok(()) => tokio::fs::rename(&program, &kept).await,
            Err(error) => Err(error),
        };
        if let Err(error) = moved {
            let _ = tokio::fs::remove_file(&kept_signature).await;
            let _ = tokio::fs::remove_dir(&place).await;
            return Err(storage(error));
        }
        // The new one is in place: an old one that cannot be removed now,
        // because it is running, does not undo that.
        let _ = self.remove_versions(base, Some(version)).await;
        Ok(())
    }

    /// Downloads one file of the source with the curl of the system, so that
    /// the application carries no HTTPS of its own (D91).
    async fn curl(&self, name: &str, to: &Path, limit: u64) -> Result<(), DownloadError> {
        let unreachable = |detail: String| DownloadError::Unreachable(detail);
        let curl = curl_path().ok_or_else(|| unreachable("no curl".to_owned()))?;
        let output = child::command(curl)
            // First, so that the curlrc of the person is not read.
            .arg("--disable")
            .args(["--fail", "--silent", "--show-error", "--globoff"])
            .args(["--location", "--max-redirs", "5"])
            .args(["--proto", self.source.protocol])
            .args(["--proto-redir", self.source.protocol])
            .args(["--connect-timeout", "15", "--max-time", "600"])
            .args(["--max-filesize", &limit.to_string()])
            .arg("--output")
            .arg(to)
            .arg("--url")
            .arg(format!("{}{name}", self.source.prefix))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|error| unreachable(format!("curl did not start: {error}")))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(unreachable(format!("{}: {}", output.status, said.trim())));
        }
        // An old curl does not stop at the limit if it was not told the
        // length before.
        let size = tokio::fs::metadata(to)
            .await
            .map_err(|error| unreachable(format!("nothing came: {error}")))?
            .len();
        if size > limit {
            return Err(unreachable(format!("{name} is bigger than {limit} bytes")));
        }
        Ok(())
    }

    /// Removes the program of that base name from every version folder but
    /// `keep`, and the folders left empty. The caller holds `folders`.
    async fn remove_versions(&self, base: &str, keep: Option<&str>) -> io::Result<()> {
        for folder in folders_in(&self.folder).await? {
            let name = folder.file_name().and_then(|name| name.to_str());
            if name.is_none_or(|name| name.starts_with(TEMPORARY) || Some(name) == keep) {
                continue;
            }
            let program = folder.join(file_name(base));
            for file in [signature_of(&program), program] {
                match tokio::fs::remove_file(file).await {
                    Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                    _ => {}
                }
            }
            // It stays if the other program is in it.
            let _ = tokio::fs::remove_dir(&folder).await;
        }
        Ok(())
    }

    /// Removes what a download of this program left if the application was
    /// closed in the middle. The caller holds the lock of the program.
    async fn remove_leftovers(&self, base: &str) {
        let start = format!("{TEMPORARY}{base}-");
        for folder in folders_in(&self.folder).await.unwrap_or_default() {
            let name = folder.file_name().and_then(|name| name.to_str());
            if name.is_some_and(|name| name.starts_with(&start)) {
                let _ = tokio::fs::remove_dir_all(folder).await;
            }
        }
    }
}

impl PluginPrograms for PluginStore {
    fn is_apart(&self, plugin: Plugin) -> bool {
        base_name(plugin).is_some()
    }

    async fn is_here(&self, plugin: Plugin) -> bool {
        self.program(plugin).await.is_some()
    }

    /// Nothing to do for a plugin that is inside.
    async fn download(&self, plugin: Plugin) -> Result<(), DownloadError> {
        let (Some(base), Some(lock)) = (base_name(plugin), self.lock(plugin)) else {
            return Ok(());
        };
        // The second to ask waits, and finds it done.
        let _one = lock.lock().await;
        if self.program(plugin).await.is_some() {
            return Ok(());
        }
        // Whatever came could not be checked.
        let (Some(_), Some(version)) = (self.key, self.version.as_deref()) else {
            return Err(DownloadError::NotTrusted);
        };
        self.remove_leftovers(base).await;
        let temporary = Temporary::new(&self.folder, base).await.map_err(storage)?;
        self.fetch(plugin, base, version, &temporary.0).await
    }

    async fn remove(&self, plugin: Plugin) -> Result<(), StorageError> {
        let (Some(base), Some(lock)) = (base_name(plugin), self.lock(plugin)) else {
            return Ok(());
        };
        // Not while it is being downloaded, which would bring it back.
        let _one = lock.lock().await;
        self.remove_leftovers(base).await;
        let _folders = self.locks.folders.lock().await;
        self.remove_versions(base, None)
            .await
            .map_err(|error| StorageError {
                message: error.to_string(),
            })
    }
}

/// A folder of its own for one download, inside the store so that what is
/// moved out of it stays in the same disk. It is gone when dropped, however
/// the download ends.
struct Temporary(PathBuf);

impl Temporary {
    async fn new(folder: &Path, base: &str) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        tokio::fs::create_dir_all(folder).await?;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = folder.join(format!("{TEMPORARY}{base}-{}-{number}", std::process::id()));
        tokio::fs::create_dir(&path).await?;
        Ok(Self(path))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        // A drop cannot wait: it is at most two files.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn storage(error: io::Error) -> DownloadError {
    DownloadError::Storage(StorageError {
        message: error.to_string(),
    })
}

fn signature_of(program: &Path) -> PathBuf {
    let mut path = program.as_os_str().to_owned();
    path.push(".sig");
    path.into()
}

/// The folders directly inside `folder`; none if it is not there.
async fn folders_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut entries = match tokio::fs::read_dir(folder).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut folders = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        // A link to a folder is not one: nothing is removed through it.
        if entry.file_type().await?.is_dir() {
            folders.push(entry.path());
        }
    }
    Ok(folders)
}

/// The whole of a file of `limit` bytes at most.
async fn read_at_most(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let too_big = || io::Error::other("not a file of a size that is read");
    // Before opening it: something that is not a file could never end.
    let about = tokio::fs::metadata(path).await?;
    if !about.is_file() || about.len() > limit {
        return Err(too_big());
    }
    let mut bytes = Vec::new();
    let file = tokio::fs::File::open(path).await?;
    file.take(limit + 1).read_to_end(&mut bytes).await?;
    if bytes.len() as u64 > limit {
        return Err(too_big());
    }
    Ok(bytes)
}

#[cfg(unix)]
async fn make_executable(program: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    tokio::fs::set_permissions(program, std::fs::Permissions::from_mode(0o700)).await
}

#[cfg(not(unix))]
async fn make_executable(_program: &Path) -> io::Result<()> {
    Ok(())
}

/// The curl that comes with the system. On Windows and macOS by its whole
/// path, so that no other takes its place.
fn curl_path() -> Option<PathBuf> {
    if cfg!(windows) {
        let system = std::env::var_os("SystemRoot")?;
        Some(Path::new(&system).join("System32").join("curl.exe"))
    } else if cfg!(target_os = "macos") {
        Some("/usr/bin/curl".into())
    } else {
        Some("curl".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_version_that_stays_in_the_folder_is_one() {
        for version in ["1.2.0", "0.1.0-rc.1+build"] {
            assert!(is_path_piece(version), "{version}");
        }
        for version in ["", ".", "..", "1/2", "..\\x", "1 2", "1\0", "ñ"] {
            assert!(!is_path_piece(version), "{version:?}");
        }
    }

    #[test]
    fn only_https_and_files_are_a_source() {
        let at = |prefix| Source::at(prefix).map(|source| source.prefix);
        assert_eq!(
            at("https://a.example/x"),
            Some("https://a.example/x/".into())
        );
        assert_eq!(at("file:///tmp/x/"), Some("file:///tmp/x/".into()));
        for prefix in ["", "http://a.example/", "ftp://a.example/", "/tmp"] {
            assert_eq!(at(prefix), None, "{prefix}");
        }
    }
}
