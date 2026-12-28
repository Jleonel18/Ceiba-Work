use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use crate::application::ports::{DownloadError, PluginPrograms, StorageError};
use crate::domain::Plugin;

#[derive(Debug, Default)]
struct State {
    apart: BTreeSet<Plugin>,
    here: BTreeSet<Plugin>,
    offline: bool,
    not_trusted: bool,
    stuck: bool,
    unpublished: BTreeSet<Plugin>,
    downloads: usize,
}

/// Programs kept in memory for tests; every plugin is inside unless told.
/// Clones share them.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPrograms(Arc<Mutex<State>>);

impl InMemoryPrograms {
    fn with<T>(&self, act: impl FnOnce(&mut State) -> T) -> T {
        act(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Those work with a program apart.
    pub fn set_apart(&self, plugins: impl IntoIterator<Item = Plugin>) {
        self.with(|state| state.apart = plugins.into_iter().collect());
    }

    pub fn set_offline(&self, offline: bool) {
        self.with(|state| state.offline = offline);
    }

    /// Whether what is downloaded was signed by someone else.
    pub fn set_not_trusted(&self, not_trusted: bool) {
        self.with(|state| state.not_trusted = not_trusted);
    }

    /// Whether the computer refuses to remove them.
    pub fn set_stuck(&self, stuck: bool) {
        self.with(|state| state.stuck = stuck);
    }

    /// That one cannot be downloaded.
    pub fn unpublish(&self, plugin: Plugin) {
        self.with(|state| state.unpublished.insert(plugin));
    }

    /// Another version of the application: none of those here is of it.
    pub fn update(&self) {
        self.with(|state| state.here.clear());
    }

    pub fn here(&self) -> Vec<Plugin> {
        self.with(|state| state.here.iter().copied().collect())
    }

    pub fn downloads(&self) -> usize {
        self.with(|state| state.downloads)
    }
}

impl PluginPrograms for InMemoryPrograms {
    fn is_apart(&self, plugin: Plugin) -> bool {
        self.with(|state| state.apart.contains(&plugin))
    }

    async fn is_here(&self, plugin: Plugin) -> bool {
        self.with(|state| state.here.contains(&plugin))
    }

    async fn download(&self, plugin: Plugin) -> Result<(), DownloadError> {
        self.with(|state| {
            if state.offline || state.unpublished.contains(&plugin) {
                return Err(DownloadError::Unreachable("no connection".to_owned()));
            }
            if state.not_trusted {
                return Err(DownloadError::NotTrusted);
            }
            state.downloads += 1;
            state.here.insert(plugin);
            Ok(())
        })
    }

    async fn remove(&self, plugin: Plugin) -> Result<(), StorageError> {
        self.with(|state| {
            if state.stuck {
                return Err(StorageError {
                    message: "in use".to_owned(),
                });
            }
            state.here.remove(&plugin);
            Ok(())
        })
    }
}
