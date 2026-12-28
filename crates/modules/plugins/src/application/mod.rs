//! Use cases of the plugins module.

mod choose;
mod erase;
mod is_chosen;
pub mod ports;
mod programs;
mod project;
mod view;

pub use choose::{ChoosePlugins, ChoosePluginsCommand, ChoosePluginsError, ChosenPlugins};
pub use erase::{ErasePluginData, ErasePluginDataError};
pub use is_chosen::{IsPluginChosen, IsPluginOn};
pub use programs::{DownloadPlugin, DownloadPluginError, KeepPrograms};
pub use project::{
    TurnProjectPlugin, TurnProjectPluginError, ViewProjectPlugins, ViewProjectPluginsError,
};
pub use view::{PluginsView, ViewPlugins, ViewPluginsError};
