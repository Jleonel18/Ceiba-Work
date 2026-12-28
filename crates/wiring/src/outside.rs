//! Who asks what is outside of Ceiba for the plugins (D91, D93): the
//! adapters built into the server, or the programs that the desktop
//! downloads. Everything else is composed the same way.

use ceiba_ai::application::ports::AiProvider;
#[cfg(feature = "built-in")]
use ceiba_ai_providers::AiProviders;
use ceiba_github::application::ports::GitHub;
#[cfg(feature = "built-in")]
use ceiba_github_api::GitHubApi;
use ceiba_plugins::application::KeepPrograms;
#[cfg(feature = "built-in")]
use ceiba_plugins::application::ports::AllInside;
use ceiba_plugins::application::ports::{DownloadError, PluginPrograms};
use tokio::task::JoinHandle;

use crate::engine::Engine;

/// The adapters of an installation to what is outside.
pub trait Outside: Send + Sync + 'static {
    type GitHub: GitHub + Send + Sync;
    type Ai: AiProvider + Send + Sync;
    type Programs: PluginPrograms + Send + Sync;

    fn github(&self) -> &Self::GitHub;
    fn ai(&self) -> &Self::Ai;
    /// The programs of the plugins that are not inside.
    fn programs(&self) -> &Self::Programs;
}

/// Everything inside, as on a server: nothing is downloaded. Unless told,
/// it asks github.com and each provider of artificial intelligence.
#[cfg(feature = "built-in")]
#[derive(Debug, Clone, Default)]
pub struct BuiltIn {
    pub github: GitHubApi,
    pub ai: AiProviders,
}

#[cfg(feature = "built-in")]
impl Outside for BuiltIn {
    type GitHub = GitHubApi;
    type Ai = AiProviders;
    type Programs = AllInside;

    fn github(&self) -> &Self::GitHub {
        &self.github
    }

    fn ai(&self) -> &Self::Ai {
        &self.ai
    }

    fn programs(&self) -> &Self::Programs {
        &AllInside
    }
}

/// When the application opens, downloads the programs of the plugins in use
/// that are not on the computer, such as after an update, and removes the
/// others (E11-7, E11-8). What fails goes to the logs: everything else
/// works, and the page «Plugins» offers to try again.
pub fn spawn_keep_programs<E: Engine>(
    storage: &E,
    programs: impl PluginPrograms + Send + Sync + 'static,
) -> JoinHandle<()> {
    let choices = storage.plugin_choices();
    tokio::spawn(async move {
        match KeepPrograms::new(&choices, &programs).execute().await {
            Ok(failed) => {
                for (plugin, error) in failed {
                    let detail = match error {
                        DownloadError::Unreachable(detail) => detail,
                        DownloadError::NotTrusted => "it was not signed by Ceiba".to_owned(),
                        DownloadError::Storage(error) => error.message,
                    };
                    tracing::warn!(
                        plugin.id = plugin.id(),
                        error.message = %detail,
                        "a plugin could not be downloaded"
                    );
                }
            }
            Err(error) => tracing::error!(
                error.message = %error.message,
                "looking after the programs of the plugins failed"
            ),
        }
    })
}
