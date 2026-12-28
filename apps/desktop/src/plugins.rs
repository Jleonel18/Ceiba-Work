//! The plugins that talk to the outside, as programs that are downloaded
//! only if somebody uses them (E11-5, D93).

use std::env::VarError;
use std::path::Path;

use ceiba_plugin_programs::{PluginStore, ProgramAi, ProgramGitHub, Source, ceiba_key};
use ceiba_wiring::Outside;

/// Where the programs are, instead of the release on GitHub: an address that
/// starts with `https://` or `file://`. Wherever they come from, only those
/// signed by Ceiba are used.
pub const PLUGINS_URL: &str = "CEIBA_PLUGINS_URL";

/// The programs of the plugins on this computer, and who asks through them.
#[derive(Debug, Clone)]
pub struct Programs {
    store: PluginStore,
    github: ProgramGitHub,
    ai: ProgramAi,
}

impl Programs {
    /// Those kept in `folder`. A mistake in the variable stops the
    /// application, as the others do.
    pub fn from_environment(folder: &Path) -> Result<Self, String> {
        let source = match std::env::var(PLUGINS_URL) {
            Ok(url) => Source::at(&url)
                .ok_or_else(|| format!("{PLUGINS_URL} must start with https:// or file://"))?,
            Err(VarError::NotPresent) => Source::release(env!("CARGO_PKG_VERSION")),
            Err(VarError::NotUnicode(_)) => return Err(format!("{PLUGINS_URL} is not text")),
        };
        Ok(Self::new(folder, source))
    }

    pub fn new(folder: &Path, source: Source) -> Self {
        let version = env!("CARGO_PKG_VERSION");
        let store = PluginStore::new(folder.to_owned(), source, ceiba_key(), version);
        Self {
            github: ProgramGitHub::new(store.clone()),
            ai: ProgramAi::new(store.clone()),
            store,
        }
    }
}

impl Outside for Programs {
    type GitHub = ProgramGitHub;
    type Ai = ProgramAi;
    type Programs = PluginStore;

    fn github(&self) -> &Self::GitHub {
        &self.github
    }

    fn ai(&self) -> &Self::Ai {
        &self.ai
    }

    fn programs(&self) -> &Self::Programs {
        &self.store
    }
}
