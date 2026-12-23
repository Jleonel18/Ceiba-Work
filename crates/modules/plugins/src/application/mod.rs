//! Use cases of the plugins module.

mod choose;
mod erase;
mod is_chosen;
pub mod ports;
mod view;

pub use choose::{ChoosePlugins, ChoosePluginsCommand, ChoosePluginsError};
pub use erase::{ErasePluginData, ErasePluginDataError};
pub use is_chosen::IsPluginChosen;
pub use view::{PluginsView, ViewPlugins, ViewPluginsError};
